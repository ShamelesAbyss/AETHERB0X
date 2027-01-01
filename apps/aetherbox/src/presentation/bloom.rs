// SPDX-License-Identifier: Apache-2.0
//! World-anchored seasonal ground cover and moving light. Insects here are
//! ambient sprites only. The Bestiary, pathfinder and census never see them.
use super::settlement::{hash, Streets};
use crate::{
    powers::Age,
    studio::{StudioAtlas, StudioFrame as F, INNER},
    studio_view::Drawing,
    view::Camera,
    World,
};
use eidolith::{entropy::EntropyCell, lumen_aion::LumenQuadInstance as Quad};
use std::f32::consts::TAU;

mod everbloom;
mod greeting;
use everbloom::Crown;

const LIMIT: usize = 360;
const MAX_ANCHORS: usize = 108;

pub(crate) struct Garden<'a> {
    world: &'a World,
    atlas: &'a StudioAtlas,
    pane: [u16; 2],
    origin: [f32; 2],
    pitch: f32,
    time: f32,
    twilight: f32,
    seed: [u16; 2],
}

#[derive(Default)]
pub(crate) struct Layers {
    pub rooted: Vec<Quad>,
    pub airborne: Vec<Quad>,
}

#[derive(Clone, Copy)]
struct Site {
    h: u32,
    x: u16,
    y: u16,
    kind: Kind,
    wet_edge: [i8; 2],
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Flowers,
    Lanterns,
    Grove,
}

fn valid(c: EntropyCell) -> bool {
    !c.burning
        && c.water_mu == 0
        && c.lava_mu == 0
        && c.ice_mu == 0
        && c.vegetation_mu >= 120
        && (28..=355).contains(&c.temp_d10)
        && matches!(F::terrain(&c), F::Meadow | F::Woodland)
}

fn hash_seeded(seed: [u16; 2], x: u16, y: u16) -> u32 {
    hash(x ^ seed[0], y ^ seed[1])
}

/// Find a genuine living display. Prefilter by the renderer’s seeded site
/// hash before reading terrain. At most 2048 candidates, 2 street projections,
/// once per shot. A full or frozen region can legitimately return nothing.
pub fn garden_view(w: &World, atlas: &StudioAtlas, pass: usize) -> Option<[u16; 2]> {
    let side = w.side();
    let pane = [720, 1440];
    let mut camera = Camera::explore(side, pane);
    camera.focus(side, pane, [0, 0], Some(5.5));
    let bed = Garden::new(w, atlas, camera, pane, 1., 0)?;
    let area = usize::from(side).pow(2);
    let start = (w.seed() as usize).wrapping_add(pass.wrapping_mul(1973));
    let mut best = None;
    let mut second = None;
    for j in 0..area.min(2048) {
        let i = start.wrapping_add(j * 251) % area;
        let x = (i % usize::from(side)) as u16;
        let y = (i / usize::from(side)) as u16;
        let h = hash_seeded(bed.seed, x, y);
        if h % 89 != 0 && h / 100 % 7 != 0 && h % 9 != 0 {
            continue;
        }
        let Some(site) = w
            .cell(x, y)
            .and_then(|c| bed.site(x, y, c, &|a, b| w.cell(a, b)))
        else {
            continue;
        };
        let score = match site.kind {
            Kind::Grove => 0,
            Kind::Lanterns => 1,
            Kind::Flowers if site.wet_edge != [0, 0] => 2,
            Kind::Flowers if h / 100 % 7 == 0 => 3,
            _ => continue,
        };
        let shot = (score, [x, y]);
        if best.map_or(true, |(s, _)| score < s) {
            second = best;
            best = Some(shot);
        } else if second.map_or(true, |(s, _)| score < s) {
            second = Some(shot);
        }
        if score == 0 && second.is_some() {
            break;
        }
    }
    for (_, point) in [best, second].into_iter().flatten() {
        camera.focus(side, pane, point, Some(5.5));
        let streets = Streets::project_at(w, camera, pane, 1.);
        let [x, y] = point;
        if streets.ground.contains_key(&(x, y))
            || streets.roofs.contains(&(x, y))
            || w.crops()
                .is_some_and(|beds| beds.plots().iter().any(|p| p.tile() == (x, y)))
        {
            continue;
        }
        return Some(point);
    }
    None
}

impl<'a> Garden<'a> {
    pub(crate) fn new(
        world: &'a World,
        atlas: &'a StudioAtlas,
        camera: Camera,
        pane: [u16; 2],
        progress: f32,
        pressure: u8,
    ) -> Option<Self> {
        let pitch = camera.pitch();
        if !world.civilizations().is_frontier()
            || pressure >= 2
            || pitch < 13.
            || pane.contains(&0)
            || !pitch.is_finite()
            || world.age() == Age::Frostveil
        {
            return None;
        }
        let seed = world.seed();
        let seed = (seed as u32) ^ ((seed >> 32) as u32).rotate_left(13);
        let time = (world.tick() % 512) as f32
            + if progress.is_finite() {
                progress.clamp(0., 1.)
            } else {
                1.
            };
        // Ambient light in the undergrowth follows a slow local cycle. A dark
        // sky can bring it on earlier, even when the cycle is at midday.
        let day = f32::from(world.age().weather().daylight_permille) / 1000.;
        let shade = ((0.74 - day) / 0.31).clamp(0., 1.);
        let twilight = shade.max((-(time * TAU / 256.).cos() * 1.55 - 0.55).clamp(0., 1.));
        Some(Self {
            world,
            atlas,
            pane,
            origin: camera.origin(pane),
            pitch,
            time,
            twilight,
            seed: [seed as u16, (seed >> 16) as u16],
        })
    }

    fn site(
        &self,
        x: u16,
        y: u16,
        c: EntropyCell,
        at: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Option<Site> {
        if !valid(c) {
            return None;
        }
        let h = hash_seeded(self.seed, x, y);
        let wooded = F::terrain(&c) == F::Woodland;
        let canopy = c.soil_moisture_mu >= 400 && h % 89 == 0;
        // As meadows become woodland, keep the sunlit gaps in the crown
        // distribution and a few nectar-rich understory patches. These sites
        // share the same world-space flowers on both sides of succession.
        let clearing = hash(x, y) >> 16 >= 45_000 && h % 100 < 25;
        let nectar = h / 100 % 7 == 0 && h % 100 < 20;
        if wooded && !canopy && !clearing && !nectar && (self.twilight < 0.02 || h % 9 != 0) {
            return None;
        }
        let mut woods = 0;
        let mut wet_edge = [0, 0];
        for [dx, dy] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
            let (Some(u), Some(v)) = (x.checked_add_signed(dx), y.checked_add_signed(dy)) else {
                continue;
            };
            let Some(n) = at(u, v) else { continue };
            if n.burning || n.lava_mu > 0 {
                return None;
            }
            if n.water_mu > 32 && n.ice_mu == 0 {
                wet_edge = [dx as i8, dy as i8]
            }
            if F::terrain(&n) == F::Woodland {
                woods += 1
            }
        }
        let kind = if wooded && canopy && woods >= 2 {
            Kind::Grove
        } else if wooded && self.twilight >= 0.02 && h % 9 == 0 {
            Kind::Lanterns
        } else if wooded {
            if !clearing && !nectar {
                return None;
            }
            Kind::Flowers
        } else {
            let odds = if self.world.age() == Age::Seedtide {
                65
            } else if woods > 0 {
                44
            } else {
                27
            };
            if wet_edge == [0, 0] && h % 100 >= odds {
                return None;
            }
            Kind::Flowers
        };
        Some(Site {
            x,
            y,
            h,
            kind,
            wet_edge,
        })
    }

    pub(crate) fn draw(
        &self,
        streets: &Streets,
        [l, t, r, b]: [u16; 4],
        spare: usize,
        crowns: &mut [Crown],
        at: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Layers {
        let mut out = Layers::default();
        let limit = spare.min(LIMIT);
        if limit < 12 {
            return out;
        }
        self.orchard(crowns, (limit - 12).min(72), &mut out);
        let mut sites = Vec::new();
        // The cached terrain grid includes two guard cells on each side. An
        // offscreen stem can therefore carry a butterfly into view.
        let side = self.world.side();
        for y in t.saturating_sub(1)..b.saturating_add(1).min(side) {
            for x in l.saturating_sub(1)..r.saturating_add(1).min(side) {
                let Some(site) = at(x, y).and_then(|c| self.site(x, y, c, &at)) else {
                    continue;
                };
                if streets.ground.contains_key(&(x, y))
                    || streets.roofs.contains(&(x, y))
                    || self
                        .world
                        .crops()
                        .is_some_and(|plots| plots.plots().iter().any(|p| p.tile() == (x, y)))
                {
                    continue;
                }
                sites.push(site);
            }
        }
        // Prefer the scarce groves. Hash order distributes an exhausted budget
        // across the whole viewport instead of starving southern shorelines.
        let rank = |s: &Site| (s.kind != Kind::Grove, s.h, s.x, s.y);
        if sites.len() > MAX_ANCHORS {
            sites.select_nth_unstable_by_key(MAX_ANCHORS, rank);
            sites.truncate(MAX_ANCHORS);
        }
        sites.sort_unstable_by_key(rank);
        for site in sites {
            let a = out.rooted.len();
            let b = out.airborne.len();
            if a + b >= limit {
                break;
            }
            self.paint(site, &mut out);
            if out.rooted.len() + out.airborne.len() > limit {
                // Never cut off a wing or leave a floating glow behind.
                out.rooted.truncate(a);
                out.airborne.truncate(b);
            }
        }
        out
    }

    fn raining(&self, x: u16, y: u16) -> bool {
        self.world.age() == Age::Veilrain
            || self.world.skyfronts().is_some_and(|s| {
                s.fronts().iter().any(|f| {
                    let range = u16::from(f.half_width) + 1;
                    x.abs_diff(f.center.0) <= range && y.abs_diff(f.center.1) <= range
                })
            })
    }

    fn paint(&self, site: Site, out: &mut Layers) {
        let Site {
            h,
            x,
            y,
            kind,
            wet_edge,
        } = site;
        let p = self.pitch;
        let a = (h >> 16) as f32 * (TAU / 65536.);
        let phase = self.time * (TAU / 32.);
        let breeze = (phase + a + f32::from(x) * 0.7).sin();
        let px = f32::from(x) + 0.29 + (h % 23) as f32 * 0.019 + f32::from(wet_edge[0]) * 0.14;
        let py = f32::from(y) + 0.4 + (h >> 9 & 15) as f32 * 0.026 + f32::from(wet_edge[1]) * 0.14;
        let center = [px, py];
        let rain = self.raining(x, y);
        if kind == Kind::Flowers {
            // Neighboring flowers share their valley's main pigment, with
            // smaller patches of a second species at close range.
            let species = hash_seeded(self.seed, x / 3, y / 3) % 3;
            let n = if p < 24. {
                1
            } else if p < 52. {
                2
            } else {
                3
            };
            for i in 0..n {
                let angle = a + i as f32 * 2.4;
                let s = if i == 0 { 0. } else { 0.25 };
                let size = (0.45 + (h >> 6 & 7) as f32 * 0.026 - i as f32 * 0.06).max(9. / p);
                let pos = [
                    px + s * angle.cos() + 0.016 * breeze,
                    py + s * angle.sin() * 0.66,
                ];
                let hue = if i == 2 || h % 8 == 0 {
                    (species + 1) % 3
                } else {
                    species
                };
                let tint = 1. - self.twilight * 0.34;
                self.plant(
                    &mut out.rooted,
                    pos,
                    hue,
                    size,
                    [tint, tint, 1., 1.],
                    h >> i & 1 != 0,
                );
            }
            if !rain
                && self.twilight < 0.92
                && p >= 21.
                && (h / 100 % 7 == 0 || wet_edge != [0, 0] && h % 4 == 1)
            {
                let count = if p >= 46. { 2 + (h >> 8 & 1) } else { 1 };
                for i in 0..count {
                    self.flutter(out, center, phase, a, i as f32, (h ^ i) & 1 == 0);
                }
            }
            return;
        }
        let grove = kind == Kind::Grove;
        if grove {
            // Clusters hug the visible base of the trees. The nearer caps
            // overlap the trunk, but never the later civic and wildlife pass.
            let sheen = 0.55 + 0.4 * self.twilight + 0.05 * (phase + a).cos();
            for (size, alpha) in [(1.85, 0.045), (1.45, 0.06), (1.12, 0.08), (0.78, 0.095)] {
                self.halo(
                    &mut out.airborne,
                    [px, py - 0.12],
                    size,
                    [0.13, 0.95, 1., alpha * sheen],
                );
            }
            for i in 0..3 {
                let theta = a + 2.1 * i as f32;
                let pos = [px + 0.33 * theta.cos(), py + 0.12 * theta.sin() + 0.08];
                self.plant(
                    &mut out.airborne,
                    pos,
                    3,
                    0.37 + 0.17 * theta.cos().abs(),
                    [1.; 4],
                    i == 1,
                );
            }
        }
        if rain || p < 16. {
            return;
        }
        let strength = if grove {
            0.35 + 0.65 * self.twilight
        } else {
            self.twilight
        };
        let total = if grove {
            6
        } else if p > 42. {
            3
        } else {
            1
        };
        for i in 0..total {
            let k = i as f32;
            let angle = phase * (0.5 + 0.125 * k) + a + 2.4 * k;
            let pulse = (0.64 + 0.36 * (phase * 1.5 + k * 1.7 + a).sin()) * strength;
            let pos = [
                px + 0.48 * angle.sin() + 0.09 * (angle * 3.).sin(),
                py - 0.57 + 0.43 * (angle * 2.).cos() + 0.07 * breeze,
            ];
            let color = if grove {
                [0.37, 1., 0.9]
            } else {
                [1., 0.94, 0.25]
            };
            let s = (0.026 + 0.026 * pulse).max(1.9 / p);
            for (radius, alpha) in [(9., 0.065), (5., 0.15), (2.6, 0.32), (1., 1.)] {
                self.halo(
                    &mut out.airborne,
                    pos,
                    radius * s,
                    [color[0], color[1], color[2], alpha * pulse],
                );
            }
        }
    }

    fn flutter(&self, out: &mut Layers, [x, y]: [f32; 2], phase: f32, a: f32, k: f32, blue: bool) {
        // A shared drift and independent wing beats. Each insect pauses low
        // over the nectar, then banks into a different figure-eight.
        let path = phase * (0.75 + k * 0.125) + a + 2.26 * k;
        let lift = (0.5 + 0.5 * (phase + a + 1.7 * k).sin()).powi(2);
        let dx = (0.12 + 0.48 * lift) * path.sin() + 0.11 * (a + phase * 0.5).cos();
        let dy = (0.1 + 0.24 * lift) * (2. * path).sin();
        let altitude = 0.13 + 0.52 * lift + 0.035 * (phase * 3. + k).cos();
        let pos = [x + dx, y + dy - altitude];
        let wing = (0.21 + 0.05 * lift - 0.013 * k).max(5. / self.pitch);
        let beat = 0.35 + 0.65 * (0.5 + 0.5 * (phase * 8. + a + k * 2.2).cos());
        let bank = 0.3 * path.cos();
        let alpha = 1. - self.twilight;
        let u = if blue { 16. } else { 0. };
        self.halo(
            &mut out.rooted,
            [x + dx + 0.05, y + dy + 0.03],
            wing * 0.95,
            [0.04, 0.09, 0.13, alpha * (0.35 - lift * 0.22)],
        );
        for d in [-1., 1.] {
            let w = wing * beat * (1. + d * bank);
            let bounds = [pos[0] + d * w * 0.46, pos[1] + 0.04 * bank * d, w, wing];
            let crop = if d < 0. {
                [u + 16., 0., u, 16.]
            } else {
                [u, 0., u + 16., 16.]
            };
            self.sprite(
                &mut out.airborne,
                F::Tuft,
                crop,
                bounds,
                [1., 1., 1., alpha],
            );
        }
        self.sprite(
            &mut out.airborne,
            F::Tuft,
            [16., 16., 32., 32.],
            [pos[0], pos[1] - 0.009, wing, wing],
            [1., 1., 1., alpha],
        );
    }

    fn halo(&self, out: &mut Vec<Quad>, [x, y]: [f32; 2], size: f32, color: [f32; 4]) {
        self.sprite(out, F::Tuft, [0., 16., 16., 32.], [x, y, size, size], color);
    }
    fn plant(
        &self,
        out: &mut Vec<Quad>,
        [x, y]: [f32; 2],
        kind: u32,
        size: f32,
        color: [f32; 4],
        flip: bool,
    ) {
        let u = (kind % 2) as f32 * 16.;
        let v = (kind / 2) as f32 * 16.;
        let mut crop = [u, v, u + 16., v + 16.];
        if flip {
            crop.swap(0, 2)
        }
        self.sprite(out, F::Bloom, crop, [x, y, size, size], color);
    }
    fn sprite(
        &self,
        out: &mut Vec<Quad>,
        frame: F,
        [l, t, r, b]: [f32; 4],
        [x, y, w, h]: [f32; 4],
        color: [f32; 4],
    ) {
        let [u, v, a, z] = self.atlas.uv(frame);
        let du = (a - u) / INNER as f32;
        let dv = (z - v) / INNER as f32;
        let [ox, oy] = self.origin;
        let p = self.pitch;
        let bounds = [
            ox + (x - w * 0.5) * p,
            oy + (y - h * 0.5) * p,
            ox + (x + w * 0.5) * p,
            oy + (y + h * 0.5) * p,
        ];
        let uv = [u + l * du, v + t * dv, u + r * du, v + b * dv];
        if let Some(mut q) = (Drawing { bounds, uv, color }).clipped(self.pane) {
            // Caps and light masks emit their own light. Compensate before
            // the single atmosphere pass normalizes all frame colors. Dark
            // shadows use the same circular mask but receive no boost.
            let glow = (frame == F::Tuft && t == 16. && l == 0. && color[1] > 0.5)
                || (frame == F::Bloom && t == 16. && l.min(r) == 16.);
            if glow {
                let gain = 1. + 0.91 * self.twilight;
                q.tr *= gain;
                q.tg *= gain;
                q.tb *= 1. + 0.29 * self.twilight;
                q.br = q.tr;
                q.bg = q.tg;
                q.bb = q.tb;
            }
            out.push(q)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        journal::{Command, Journal},
        Preset,
    };
    use eidolith::entropy::EntropyMaterial;

    fn scene() -> (World, StudioAtlas, Camera) {
        (
            World::new_frontier(9181, Preset::Watershed, 64).unwrap(),
            StudioAtlas::bake(9181).unwrap(),
            Camera::explore(64, [960; 2]),
        )
    }

    #[test]
    fn a_bank_must_be_live_ground_and_fire_closes_it() {
        let (world, atlas, camera) = scene();
        let g = Garden::new(&world, &atlas, camera, [960; 2], 0., 0).unwrap();
        let c = EntropyCell {
            vegetation_mu: 300,
            material: EntropyMaterial::Soil,
            temp_d10: 200,
            ..Default::default()
        };
        let water = EntropyCell { water_mu: 48, ..c };
        let fire = EntropyCell { burning: true, ..c };
        let stream = |x, _| if x == 9 { Some(water) } else { None };
        let bank = g.site(8, 9, c, &stream).unwrap();
        assert!(bank.kind == Kind::Flowers);
        assert_eq!(bank.wet_edge, [1, 0]);
        for bare in [
            water,
            fire,
            EntropyCell { ice_mu: 10, ..c },
            EntropyCell {
                vegetation_mu: 0,
                ..c
            },
            EntropyCell { lava_mu: 1, ..c },
        ] {
            assert!(g.site(8, 9, bare, &stream).is_none());
        }
        assert!(g.site(8, 9, c, &|_, _| Some(fire)).is_none());
    }

    #[test]
    fn a_nectar_patch_survives_the_transition_to_woodland() {
        let (world, atlas, camera) = scene();
        let garden = Garden::new(&world, &atlas, camera, [960; 2], 0., 0).unwrap();
        let meadow = world.cell(25, 26).unwrap();
        let woodland = EntropyCell {
            vegetation_mu: 700,
            ..meadow
        };
        assert_eq!(F::terrain(&meadow), F::Meadow);
        assert_eq!(F::terrain(&woodland), F::Woodland);
        for c in [meadow, woodland] {
            let patch = garden.site(25, 26, c, &|_, _| Some(woodland)).unwrap();
            assert!(patch.kind == Kind::Flowers);
            let mut out = Layers::default();
            garden.paint(patch, &mut out);
            assert!(!out.rooted.is_empty());
        }
    }

    #[test]
    fn flower_shadows_and_flight_follow_the_world_without_writing_it() {
        let (world, atlas, mut camera) = scene();
        let pane = [960; 2];
        camera.focus(64, pane, [25, 26], Some(6.5));
        let sample = |streets: &Streets, progress| {
            Garden::new(&world, &atlas, camera, pane, progress, 0)
                .unwrap()
                .draw(streets, [23, 24, 28, 29], LIMIT, &mut [], |x, y| {
                    world.cell(x, y)
                })
        };
        let bytes = world.canonical_bytes().unwrap();
        let mut streets = Streets::default();
        let early = sample(&streets, 0.);
        assert!(!early.rooted.is_empty() && !early.airborne.is_empty());
        assert_eq!(early.airborne, sample(&streets, 0.).airborne);
        assert_ne!(early.airborne, sample(&streets, 0.8).airborne);
        for y in 23..=29 {
            for x in 22..=28 {
                if x % 2 == 0 {
                    streets.ground.insert((x, y), (F::Barley, 1., None));
                } else {
                    streets.roofs.insert((x, y));
                }
            }
        }
        let occupied = sample(&streets, 0.8);
        assert!(occupied.airborne.is_empty() && occupied.rooted.is_empty());
        assert_eq!(bytes, world.canonical_bytes().unwrap());
    }

    #[test]
    fn weather_and_pressure_gate_glows_and_the_packet_reserve() {
        let (mut world, atlas, mut camera) = scene();
        let mut journal = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
        let pane = [960; 2];
        camera.focus(64, pane, [31, 31], Some(25.));
        assert!(Garden::new(&world, &atlas, camera, pane, 0., 2).is_none());
        assert!(Garden::new(&world, &atlas, Camera::fit(64, [320; 2]), [320; 2], 0., 0).is_none());
        let draw = |world: &World, spare| {
            Garden::new(world, &atlas, camera, pane, 0.5, 0)
                .unwrap()
                .draw(
                    &Streets::default(),
                    [18, 18, 45, 45],
                    spare,
                    &mut [],
                    |x, y| world.cell(x, y),
                )
        };
        journal
            .commit(&mut world, Command::Age(Age::Veilrain))
            .unwrap();
        let rainy = draw(&world, LIMIT);
        journal
            .commit(&mut world, Command::Age(Age::Dusktide))
            .unwrap();
        let dusk = draw(&world, LIMIT);
        assert!(dusk.airborne.len() > rainy.airborne.len());
        for spare in [0, 1, 11, 12, 34, 100, 200, 359, 360, 1230] {
            let l = draw(&world, spare);
            assert!(l.airborne.len() + l.rooted.len() <= spare.min(LIMIT));
            for q in l.airborne.iter().chain(&l.rooted) {
                assert!(
                    q.x0 >= 0.
                        && q.y0 >= 0.
                        && q.x1 <= 960.
                        && q.y1 <= 960.
                        && q.x0 < q.x1
                        && q.y0 < q.y1
                );
            }
        }
        journal
            .commit(&mut world, Command::Age(Age::Frostveil))
            .unwrap();
        assert!(Garden::new(&world, &atlas, camera, pane, 0., 0).is_none());
    }
}
