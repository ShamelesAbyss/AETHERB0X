// SPDX-License-Identifier: Apache-2.0
//! Peaceful Frontier. Each flowering tree is a normal projected tree first.
//! Neither a garden nor a flight can consume a settlement or actor slot.
use super::{hash_seeded, valid, Garden, Layers, F, TAU};
use crate::{powers::Age, studio_view::StudioOverlay};
use eidolith::entropy::EntropyCell;

#[derive(Clone, Copy)]
pub(crate) struct Crown {
    pub(crate) index: usize,
    tile: [u16; 2],
    feet: [f32; 2],
    size: f32,
    h: u32,
    petals: [f32; 3],
}

impl Garden<'_> {
    /// Keep the tree's roots, scale, depth and projected shadow. Moisture
    /// and vegetation come from the live cell, including player interventions.
    pub(crate) fn blossom(
        &self,
        index: usize,
        tile: [u16; 2],
        c: EntropyCell,
        tree: &mut StudioOverlay,
    ) -> Option<Crown> {
        if !matches!(
            tree.frame,
            F::Cherry | F::Crown | F::Osier | F::CopperBeech | F::OldOak | F::RedMaple
        ) || !self.world.civilizations().peaceful()
            || c.vegetation_mu < 500
            || c.soil_moisture_mu < 300
            || c.temp_d10 < 65
            || c.elevation_cm > 170
            || !valid(c)
        {
            return None;
        }
        let [x, y] = tile;
        let age = self.world.age();
        let h = hash_seeded(self.seed, x, y);
        let autumn = age == Age::Amberwane;
        let odds = match age {
            Age::Seedtide | Age::Amberwane => 55,
            Age::Thawreach => 40,
            _ => 27,
        };
        if h % 100 >= odds {
            return None;
        }
        // Valley-scale colour families. Warm maples and beech replace
        // the rose, lilac and apricot bloom in Amberwane.
        let valley = hash_seeded(self.seed, x / 4, y / 4) % 3;
        let (frame, rgb, petals) = match (autumn, valley) {
            (true, 0) => (F::RedMaple, [1., 0.86, 0.83], [1., 0.3, 0.12]),
            (true, _) => (F::CopperBeech, [1., 1., 0.74], [1., 0.71, 0.16]),
            (_, 0) => (F::Cherry, [1.35, 0.93, 1.28], [1., 0.62, 0.82]),
            (_, 1) => (F::Cherry, [0.92, 1.12, 1.48], [0.94, 0.77, 1.]),
            _ => (F::Cherry, [1.31, 1.26, 0.97], [1., 0.84, 0.68]),
        };
        tree.frame = frame;
        let light = 0.91 + 0.09 * ((h >> 8) & 15) as f32 / 15.;
        tree.tint = [rgb[0] * light, rgb[1] * light, rgb[2] * light, 1.];
        Some(Crown {
            index,
            tile,
            feet: tree.feet,
            size: tree.size_tiles,
            h,
            petals,
        })
    }

    pub(super) fn orchard(&self, crowns: &mut [Crown], limit: usize, out: &mut Layers) {
        if self.pitch < 24. || limit == 0 || crowns.is_empty() {
            return;
        }
        // Bound both the number of emitters and the route search. Seed order
        // spreads the chosen trees around a crowded view.
        let rank = |c: &Crown| (c.h, c.tile);
        let count = crowns.len().min(15);
        if crowns.len() > count {
            crowns.select_nth_unstable_by_key(count, rank);
        }
        let crowns = &mut crowns[..count];
        crowns.sort_unstable_by_key(rank);
        let drops = if self.pitch >= 46. { 2 } else { 1 };
        let blossoms = self.world.age() != Age::Amberwane;
        let cost = if blossoms { drops * 2 } else { drops };
        for c in crowns.iter() {
            let [x, y] = c.tile;
            let rain = self.raining(x, y);
            if out.airborne.len() + cost > limit {
                break;
            }
            for i in 0..drops {
                if blossoms {
                    self.spray(out, *c, i);
                }
                self.shed(out, *c, i as f32, rain);
            }
        }
        if self.pitch < 36.
            || self.twilight >= 0.9
            || self.world.age() == Age::Amberwane
            || out.airborne.len() + 12 > limit
        {
            return;
        }
        // One loose procession between two dry, visible crowns. The
        // butterflies carry their own lag, wing beats and ground shadows.
        let mut dry = crowns
            .iter()
            .filter(|c| !self.raining(c.tile[0], c.tile[1]));
        let Some(from) = dry.next() else {
            return;
        };
        let Some(to) = dry.find(|to| {
            let dx = from.feet[0] - to.feet[0];
            let dy = from.feet[1] - to.feet[1];
            (4.0..=25.0).contains(&(dx * dx + dy * dy))
        }) else {
            return;
        };
        let phase = self.time * (TAU / 32.);
        let a = (from.h >> 16) as f32 * (TAU / 65536.);
        for i in 0..3 {
            let k = i as f32;
            let u = phase * 0.5 + a - k * 0.37;
            let f = 0.5 - 0.5 * u.cos();
            let mid = [
                from.feet[0] + (to.feet[0] - from.feet[0]) * f + 0.29 * u.sin(),
                from.feet[1] + (to.feet[1] - from.feet[1]) * f - 0.11 + 0.32 * (u + k).sin(),
            ];
            self.flutter(out, mid, phase, a, k, (from.h ^ i) & 1 == 0);
        }
    }

    // Two asymmetric sprays on the sunward branches. The flower heads
    // share the crown's own pivot and move with it in the breeze.
    fn spray(&self, out: &mut Layers, c: Crown, index: usize) {
        let side = if (c.h as usize ^ index) & 1 == 0 {
            -1.
        } else {
            1.
        };
        let offset = ((c.h >> 16) & 7) as f32 * 0.009;
        let x = c.feet[0] + side * c.size * (0.14 + offset);
        let y = c.feet[1]
            + (0.28 + 0.2 * index as f32 + offset - self.atlas.pivot(F::Cherry)[1] / 32.) * c.size;
        let size = c.size * (0.126 + offset);
        let mut spray = match ((c.h >> 5) as usize + index) % 3 {
            0 => [1., 1., 15., 9.],
            1 => [17., 1., 31., 8.],
            _ => [5., 17., 15., 24.],
        };
        if side < 0. {
            spray.swap(0, 2);
        }
        let [r, g, b] = c.petals;
        self.sprite(
            &mut out.airborne,
            F::Bloom,
            spray,
            [x, y, size, size * 0.57],
            [r * 1.32, g * 1.39, b * 1.35, 0.97],
        );
    }

    fn shed(&self, out: &mut Layers, c: Crown, k: f32, rain: bool) {
        let time = self.time * (1. / 32.);
        let a = ((c.h >> 8) & 255) as f32 / 256. + k * 0.37;
        let fall = (time * if rain { 2. } else { 1. } + a).fract();
        let angle = TAU * (a + fall * 1.5);
        let wind = 0.57 + 0.18 * (TAU * time * 0.5).sin();
        let dx = 0.2 * (a * TAU).sin() * c.size + fall * wind + 0.12 * angle.sin();
        let dy = (fall - 1.) * 0.58 * c.size + 0.025 * (angle * 2.).cos();
        let size = (0.091 - 0.009 * k).max(3. / self.pitch);
        let width = size * (0.31 + 0.69 * angle.cos().abs());
        let [r, g, b] = c.petals;
        let alpha = (fall * 6.).min((1. - fall) * 4.).min(1.) * if rain { 0.58 } else { 0.94 };
        // Reuse the detached white daisy head, without its green stem.
        self.sprite(
            &mut out.airborne,
            F::Bloom,
            [6., 18., 11., 22.],
            [c.feet[0] + dx, c.feet[1] + dy, width, size * 0.79],
            [r, g, b, alpha],
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        journal::{Command, Journal},
        presentation::{countryside, settlement::Streets, WorldUi},
        studio::StudioAtlas,
        view::Camera,
        Preset, World,
    };

    fn scene() -> (World, Journal, StudioAtlas, Camera) {
        let mut camera = Camera::explore(64, [960; 2]);
        camera.focus(64, [960; 2], [16, 23], Some(8.));
        (
            World::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap(),
            Journal::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap(),
            StudioAtlas::bake(9181).unwrap(),
            camera,
        )
    }

    #[test]
    fn only_living_deciduous_trees_in_peaceful_valleys_bloom() {
        let (world, _, atlas, camera) = scene();
        let normal = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
        let make = |w| Garden::new(w, &atlas, camera, [960; 2], 0., 0).unwrap();
        let g = make(&world);
        let c = world.cell(15, 23).unwrap();
        let base = countryside::detail(0, [15, 23], c, g.pitch, 45000, 0.).unwrap();
        let mut tree = base;
        assert!(make(&normal).blossom(0, [15, 23], c, &mut tree).is_none());
        for unsuitable in [
            EntropyCell { burning: true, ..c },
            EntropyCell { lava_mu: 1, ..c },
            EntropyCell { water_mu: 1, ..c },
            EntropyCell { ice_mu: 1, ..c },
            EntropyCell {
                vegetation_mu: 499,
                ..c
            },
            EntropyCell {
                soil_moisture_mu: 290,
                ..c
            },
            EntropyCell { temp_d10: 50, ..c },
            EntropyCell {
                elevation_cm: 201,
                ..c
            },
        ] {
            assert!(g.blossom(0, [15, 23], unsuitable, &mut tree).is_none());
        }
        assert_eq!((tree.frame, tree.tint), (base.frame, base.tint));
        tree.frame = F::Cedar;
        assert!(g.blossom(0, [15, 23], c, &mut tree).is_none());
        tree = base;
        g.blossom(0, [15, 23], c, &mut tree).unwrap();
        assert_eq!(tree.frame, F::Cherry);
        assert_eq!(
            (tree.feet, tree.size_tiles, tree.stable_id),
            (base.feet, base.size_tiles, base.stable_id)
        );
    }

    #[test]
    fn a_dry_pair_supports_a_whole_flight_until_the_weather_turns() {
        let (mut w, mut journal, atlas, camera) = scene();
        for age in [
            Age::Seedtide,
            Age::Stillglass,
            Age::Veilrain,
            Age::Dusktide,
            Age::Amberwane,
        ] {
            if age != w.age() {
                journal.commit(&mut w, Command::Age(age)).unwrap();
            }
            let g = Garden::new(&w, &atlas, camera, [960; 2], 0., 0).unwrap();
            let mut crowns = [[15, 23], [18, 25]].map(|tile| {
                let c = w.cell(tile[0], tile[1]).unwrap();
                let mut tree = countryside::detail(0, tile, c, g.pitch, 45000, 0.).unwrap();
                let crown = g.blossom(0, tile, c, &mut tree).unwrap();
                assert_eq!(tree.frame == F::Cherry, age != Age::Amberwane);
                crown
            });
            let mut display = Layers::default();
            g.orchard(&mut crowns, 72, &mut display);
            assert_eq!(
                display.rooted.len(),
                if matches!(age, Age::Seedtide | Age::Stillglass) {
                    3
                } else {
                    0
                }
            );
            assert!(!display.airborne.is_empty());
            let mut short = Layers::default();
            g.orchard(&mut crowns, 19, &mut short);
            assert!(short.rooted.is_empty());
            for spare in [0, 11, 12, 17, 20, 29, 32, 60, 360, 400] {
                let g = Garden::new(&w, &atlas, camera, [960; 2], 0., 0).unwrap();
                let layers = g.draw(
                    &Streets::default(),
                    [12, 19, 20, 27],
                    spare,
                    &mut crowns,
                    |x, y| w.cell(x, y),
                );
                assert!(layers.rooted.len() + layers.airborne.len() <= spare.min(360));
            }
        }
    }

    #[test]
    fn a_real_observation_animates_without_advancing_the_save() {
        let (mut w, mut journal, atlas, camera) = scene();
        journal.commit(&mut w, Command::Age(Age::Seedtide)).unwrap();
        let snapshot = w.canonical_bytes().unwrap();
        let bytes = journal.encode();
        let mut ui = WorldUi::compact();
        ui.observe(true);
        let render = |p| ui.frame_at_progress(&w, &atlas, camera, [960; 2], p);
        let still = render(0.25);
        assert_eq!(still, render(0.25));
        assert_ne!(still, render(0.75));
        assert_eq!(w.canonical_bytes().unwrap(), snapshot);
        assert_eq!(journal.encode(), bytes);
    }
}
