// SPDX-License-Identifier: Apache-2.0
//! Shallow lenses, travelling swell and luminous plankton. A pure visual
//! projection of the sampled surface. These accents never count as actors.
use super::{Drawing, EntropyCell, LumenQuadInstance};
use crate::{
    powers::Age,
    studio::{StudioAtlas, StudioFrame as F},
};
use eidolith::worldforge::cosmogenesis::descriptor::hash_domain;
use std::f32::consts::TAU;

const MARINE_QUOTA: usize = 224;
const SUN_QUOTA: usize = 156;

/// Keep a stable geographic subset when a full archipelago overfills the
/// surface budget. Sand lines precede corners, which precede animated crests.
/// The max heap contains only rank and slot, never more than 448 entries.
pub(super) const SHORE_QUOTA: usize = 448;

#[derive(Default)]
pub(super) struct Shoreline {
    ranks: std::collections::BinaryHeap<(u64, usize)>,
    layers: Vec<(bool, LumenQuadInstance)>,
}

impl Shoreline {
    pub(super) fn offer(&mut self, [x, y]: [u16; 2], frame: F, q: LumenQuadInstance) {
        let crest = matches!(
            frame,
            F::CurrentEast | F::CurrentSouth | F::SwellA | F::SwellB
        );
        let class = if crest {
            2
        } else if frame == F::FoamCorner {
            1
        } else {
            0
        };
        let at = (u32::from(y) << 16) | u32::from(x);
        let rank = (class << 32) | u64::from(at.wrapping_mul(0x9e37_79b9));
        let slot = if self.layers.len() == SHORE_QUOTA {
            if self.ranks.peek().is_some_and(|&(other, _)| rank >= other) {
                return;
            }
            let Some((_, slot)) = self.ranks.pop() else {
                return;
            };
            self.layers[slot] = (crest, q);
            slot
        } else {
            self.layers.push((crest, q));
            self.layers.len() - 1
        };
        self.ranks.push((rank, slot));
    }

    pub(super) fn append(
        mut self,
        mut currents: Vec<LumenQuadInstance>,
        mut glints: Vec<LumenQuadInstance>,
        ground: &mut Vec<LumenQuadInstance>,
    ) {
        let budget = SHORE_QUOTA.min(10_750usize.saturating_sub(ground.len()));
        self.layers.sort_unstable_by_key(|&(crest, _)| crest);
        self.layers.truncate(budget);
        glints.truncate(budget - self.layers.len());
        currents.truncate(budget - self.layers.len() - glints.len());
        ground.extend(currents);
        ground.extend(glints);
        ground.extend(self.layers.into_iter().map(|(_, q)| q));
    }
}

/// Both water atlas materials have different albedos. Join them at the
/// hydraulic boundary (120), then attenuate red before green and blue.
pub(super) fn water_light(c: EntropyCell) -> [f32; 4] {
    let d = c.water_mu.min(4200) as f32;
    let (mut r, g, b) = if d < 120. {
        let t = d / 120.;
        (0.97 - 0.59 * t, 0.99 - 0.255 * t, 0.98 - 0.107 * t)
    } else {
        let shelf = 1. / (1. + (d - 120.) * 0.0042);
        let sea = 1. / (1. + (d - 120.) * 0.001);
        (
            0.16 + 0.75 * shelf,
            0.08 + 0.88 * sea,
            0.13 + 0.79 * sea.sqrt(),
        )
    };
    // Suspended particles reflect warmer light, distinct from a settled bank.
    let silt = (c.sediment_suspended_mu as f32 / d.max(40.)).min(1.);
    r += (1. - r) * silt;
    [r, g * (1. - 0.17 * silt), b * (1. - 0.37 * silt), 1.]
}

#[derive(Clone, Copy)]
pub(crate) struct Tide {
    seed: u64,
    time: f32,
    wind: f32,
    dusk: bool,
    amber: bool,
    clarity: f32,
}

impl Tide {
    pub(crate) fn new(seed: u64, tick: u64, progress: f32, age: Age) -> Self {
        let time = ((tick % 8000) as f32 + progress.clamp(0., 1.)) / 8.;
        Self {
            seed,
            time,
            wind: if age == Age::Veilrain { 1.7 } else { 1. },
            dusk: age == Age::Dusktide,
            amber: matches!(age, Age::Amberwane | Age::Thawreach),
            clarity: 1. - f32::from(age.weather().fog_permille) / 1000.,
        }
    }

    pub(super) fn wind(self, x: u16, y: u16) -> f32 {
        (f32::from(x) * 0.54 + f32::from(y) * 0.3 - self.time * TAU * 0.3).sin() * 0.026 * self.wind
    }

    /// Each boundary uses the same world coordinate on both sides. Sampling
    /// inside guarded atlas UVs leaves room for sub-tile refraction without
    /// uploading a new texture. Two crossing wave trains shade existing quads.
    pub(super) fn refract(
        self,
        [x, y]: [u16; 2],
        stride: u16,
        uv: &mut [f32; 4],
        top: &mut [f32; 4],
        bottom: &mut [f32; 4],
    ) {
        let [u, v, r, b] = *uv;
        let t = self.time * TAU;
        let a = f32::from(x) * 0.53 + (self.seed & 255) as f32;
        let cross = (a * 0.69 - t * 0.053).sin();
        let sway = (f32::from(y) * 0.9 - t * 0.13).sin() * 0.055;
        let offset = |i: u16| {
            let seed = (f32::from(i) * 35.71).sin() * 0.093;
            if i / stride % 2 == 0 {
                0.16 + seed
            } else {
                0.84 + seed
            }
        };
        uv[0] = u + (r - u) * (offset(x) + sway);
        uv[2] = u + (r - u) * (offset(x.saturating_add(stride)) + sway);
        for (yy, color, coord) in [(y, top, 1), (y.saturating_add(stride), bottom, 3)] {
            let line = f32::from(yy);
            let swell = (line * 0.97 + a * 0.46 + cross - t * 0.083).sin();
            let light = (line * 1.67 - a * 0.51 + t * 0.16).sin();
            let gain = (swell * 0.076 + light * 0.046) * self.wind;
            let lane = self.path(f32::from(x) + f32::from(stride) * 0.5, line);
            let shine = lane * (0.44 + 0.15 * light + 0.1 * swell) * self.clarity;
            let [red, green, blue] = if self.dusk {
                [0.75, 0.72, 0.98]
            } else if self.amber {
                [1.2, 0.59, 0.08]
            } else {
                [0.57, 0.53, 0.33]
            };
            color[0] = (color[0] * (1. + gain) + shine * red).min(1.);
            color[1] = (color[1] * (0.92 + gain) + shine * green).min(1.);
            color[2] = (color[2] * (1. + gain * 0.63) + shine * blue).min(1.);
            uv[coord] = v + (b - v) * (offset(yy) + 0.046 * light);
        }
    }

    /// A broad path of sky light bends across world space. The same water
    /// coordinate sees the same phase from every camera, including at pause.
    fn path(self, x: f32, y: f32) -> f32 {
        let bend = (0.60 * y - self.time * TAU * 0.071).sin() * 0.63;
        let offset = (self.seed & 31) as f32 * 0.5;
        let axis = (x - 0.16 * y - offset + bend) * 0.05 + self.time * 0.007;
        (0.5 + 0.5 * (axis * TAU).cos()).powi(11)
    }

    pub(super) fn reflections(
        self,
        [x, y]: [u16; 2],
        bounds: [f32; 4],
        atlas: &StudioAtlas,
        pane: [u16; 2],
        out: &mut Vec<LumenQuadInstance>,
    ) {
        if out.len() >= SUN_QUOTA {
            return;
        }
        let [l, t, r, b] = bounds;
        let pitch = r - l;
        let key = hash_domain(self.seed, 0x53555246, 0, i32::from(x), i32::from(y), 0);
        let sample = |n: u32| f32::from((key >> n) as u8) / 255.;
        // At a distance retain a geographically stable subset of the same
        // lights. Stronger reflections stay visible for longer.
        let lane = self.path(f32::from(x) + 0.5, f32::from(y) + 0.5);
        let scale = ((pitch - 10.) / 55.).clamp(0., 1.);
        let density = (0.08 + 0.92 * scale) * (0.2 + lane);
        // Ease highlights through the zoom and illumination thresholds.
        let fade = ((density - sample(0)) * 12.).clamp(0., 1.);
        if fade <= 0. {
            return;
        }
        let cycle = (self.time * 0.19 + sample(16)).fract();
        let pulse = (cycle * std::f32::consts::PI).sin();
        let power = (0.26 + 0.74 * lane.sqrt()) * fade;
        let color = if self.dusk {
            [0.72, 1., 1.]
        } else if self.amber {
            [1., 0.78, 0.38]
        } else if self.wind > 1. {
            [0.63, 0.88, 1.]
        } else {
            [1., 1., 0.87]
        };
        let f = if key & 0x400 != 0 {
            F::SwellA
        } else {
            F::SwellB
        };
        let mut uv = atlas.uv(f);
        if key & 0x800 != 0 {
            uv.swap(0, 2);
        }
        if key & 0x1000 != 0 {
            uv.swap(1, 3);
        }
        let span = 0.54 + sample(32) * 0.39;
        let height = 0.45 + sample(40) * 0.22;
        let left = l + (1. - span) * sample(48) * pitch;
        let top = t + (1. - height) * cycle * (b - t);
        let light =
            power * (0.26 + 0.74 * self.clarity) * if self.dusk || self.amber { 1.42 } else { 1. };
        if let Some(q) = (Drawing {
            bounds: [left, top, left + span * pitch, top + height * (b - t)],
            uv,
            color: [color[0], color[1], color[2], light * pulse],
        })
        .clipped(pane)
        {
            out.push(q);
        }
        if lane > 0.17 && pitch > 34. && out.len() < SUN_QUOTA && key & 0x2000 == 0 {
            let cx = left + span * pitch * 0.5;
            let cy = top + height * (b - t) * 0.405;
            let width = (0.064 + 0.15 * sample(24)) * pitch;
            // The narrow flare lies strictly within its water tile.
            let half = width.min(cx - l).min(r - cx).min(cy - t).min(b - cy);
            if let Some(q) = (Drawing {
                bounds: [cx - half, cy - half, cx + half, cy + half],
                uv: atlas.uv(F::SunStar),
                color: [
                    1.,
                    1.,
                    1.,
                    pulse.powi(5)
                        * light
                        * ((pitch - 34.) / 8.).clamp(0., 1.)
                        * ((lane - 0.17) * 8.).clamp(0., 1.),
                ],
            })
            .clipped(pane)
            {
                out.push(q);
            }
        }
    }

    /// Mirror only a surviving ship. Broken bands lean with phase and stop at
    /// real dry, frozen or missing tiles. Budget comes from spare shadows.
    pub(super) fn mirror(
        self,
        hull: &LumenQuadInstance,
        feet: f32,
        grid: &super::TerrainGrid,
        origin: [f32; 2],
        pitch: f32,
        pane: [u16; 2],
    ) -> [Option<LumenQuadInstance>; 4] {
        let reach = 0.61;
        let top = feet + (feet - hull.y1) * reach;
        let height = (hull.y1 - hull.y0) * reach;
        let bands = [0., 0.22, 0.46, 0.66, 1.];
        std::array::from_fn(|i| {
            let offset = (self.time * TAU * 0.38 + i as f32 * 2.1).sin() * pitch * 0.05 * self.wind;
            let l = hull.x0 + offset;
            let r = hull.x1 + offset;
            let t = top + height * bands[i];
            let b = top + height * (bands[i + 1] - 0.028);
            let cell = |v: f32, k: usize| ((v - origin[k]) / pitch).floor() as i32;
            let x0 = cell(l, 0);
            let x1 = cell(r, 0);
            let y0 = cell(t, 1);
            let y1 = cell(b, 1);
            if x0 < 0 || y0 < 0 || x1 - x0 > 3 || y1 - y0 > 2 {
                return None;
            }
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let c = grid.get(x as u16, y as u16)?;
                    if c.water_mu < 33 || c.ice_mu > 0 || c.lava_mu > 0 || c.burning {
                        return None;
                    }
                }
            }
            let v = |i: usize| hull.v1 + (hull.v0 - hull.v1) * bands[i];
            Drawing {
                bounds: [l, t, r, b],
                uv: [hull.u0, v(i), hull.u1, v(i + 1)],
                color: [0.55, 0.83, 1., (0.55 - 0.09 * i as f32) * self.clarity],
            }
            .clipped(pane)
        })
    }

    pub(super) fn details(
        self,
        [x, y]: [u16; 2],
        c: EntropyCell,
        bounds: [f32; 4],
        pane: [u16; 2],
        out: &mut Vec<LumenQuadInstance>,
    ) {
        if out.len() + 16 > MARINE_QUOTA {
            return;
        }
        let [l, t, r, b] = bounds;
        let pitch = r - l;
        let key = hash_domain(self.seed, 0x5345_414c, 0, i32::from(x), i32::from(y), 0);
        // Increase frequency only where each accent has a readable footprint.
        let chance = if pitch >= 80. {
            136
        } else if pitch >= 40. {
            66
        } else if pitch >= 20. {
            19
        } else {
            4
        };
        if key as u8 >= chance {
            return;
        }
        let random = |n: u32| f32::from((key >> n) as u8) / 255.;
        let phase = TAU * (self.time * 0.24 + random(32));
        let (wave, drift) = phase.sin_cos();
        let center = 0.32 + 0.36 * random(8);
        let row = 0.40 + 0.37 * random(16);
        let mut stroke = |x: f32, y: f32, w: f32, h: f32, color| {
            let bounds = [
                (l + x * pitch).max(l),
                (t + y * pitch).max(t),
                (l + (x + w) * pitch).min(r),
                (t + (y + h) * pitch).min(b),
            ];
            if let Some(mut q) = (Drawing {
                bounds,
                uv: [0., 0., 1., 1.],
                color,
            })
            .clipped(pane)
            {
                q.flags = 0;
                out.push(q);
            }
        };
        if pitch >= 34. && c.water_mu < 620 && random(24) < 0.54 && c.temp_d10 > 75 {
            // Shallow sunlit beds. Each blade bends farther at its tip.
            let coral = random(40) > 0.70;
            let body = if coral {
                [0.90, 0.42, 0.34, 0.69]
            } else {
                [0.02, 0.29, 0.27, 0.65]
            };
            let tips = if coral {
                [1., 0.75, 0.55, 0.91]
            } else {
                [0.55, 0.89, 0.54, 0.64]
            };
            let blades = 2 + ((key >> 56) as u8 % 4);
            let span = f32::from(blades) * 0.078;
            stroke(
                center - 0.50 * span,
                row,
                span + 0.06,
                0.048,
                [0., 0.17, 0.25, 0.32],
            );
            for i in 0..blades {
                let offset = f32::from(i) - 0.5 * f32::from(blades - 1);
                let x = center + 0.077 * offset;
                let h = 0.085 + random(11 + u32::from(i) * 7) * 0.19;
                let bend = 0.026 * wave + offset * 0.013;
                let width = if coral { 0.064 } else { 0.045 };
                stroke(x, row - h * 0.55, width, h * 0.63, body);
                stroke(x + bend, row - h, width, h * 0.57, body);
                stroke(x + bend * 1.55, row - h - 0.03, width, 0.06, tips);
            }
        } else if self.dusk && pitch >= 26. {
            for i in 0..4 {
                let a = phase + 1.4 * i as f32;
                let x = center + 0.12 * (i as f32 - 1.5) + 0.06 * drift;
                let y = row + 0.091 * a.sin();
                let glow = 0.63 + 0.36 * a.cos();
                stroke(
                    x - 0.031,
                    y - 0.031,
                    0.101,
                    0.101,
                    [0.04, 0.97, 0.98, glow * 0.26],
                );
                stroke(x, y, 0.039, 0.039, [0.49, 1., 0.97, glow]);
            }
        } else {
            let y = row + 0.11 * wave;
            let x = center - 0.21 + 0.06 * drift;
            let h = (0.81 / pitch).max(0.023);
            let alpha = 0.07 + 0.18 * (0.5 + drift * 0.5);
            let span = 0.24 + 0.15 * random(45);
            stroke(x, y, span, h, [0.78, 0.99, 1., alpha]);
            stroke(
                x + span * 0.55,
                y - 1.2 * h,
                0.18,
                h,
                [0.86, 1., 0.99, alpha * 0.87],
            );
            stroke(
                x + span * random(30),
                y + 2.2 * h,
                0.14,
                h,
                [0.61, 0.94, 1., alpha * 0.68],
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moving_lenses_stay_in_their_assigned_tile_and_pause_exactly() {
        for age in [Age::Stillglass, Age::Dusktide, Age::Veilrain] {
            let sample = |time: u64, progress| {
                let tide = Tide::new(u64::MAX, time, progress, age);
                let mut uv = [0.14, 0.21, 0.22, 0.27];
                let mut top = [0.91; 4];
                let mut bottom = [0.9; 4];
                tide.refract([44, 62], 1, &mut uv, &mut top, &mut bottom);
                assert!([uv[0], uv[2]].iter().all(|v| (0.14..=0.22).contains(v)));
                assert!([uv[1], uv[3]].iter().all(|v| (0.21..=0.27).contains(v)));
                (uv, top, bottom)
            };
            assert_eq!(sample(12, 1.), sample(13, 0.));
            assert_ne!(sample(12, 0.), sample(12, 0.7));
            let mut out = Vec::new();
            let tide = Tide::new(9181, 32, 0.7, age);
            for y in 0..32 {
                for x in 0..32 {
                    tide.details(
                        [x, y],
                        EntropyCell {
                            water_mu: 200,
                            ..Default::default()
                        },
                        [-20., 8., 108., 136.],
                        [120, 120],
                        &mut out,
                    );
                }
            }
            assert!(!out.is_empty() && out.len() <= MARINE_QUOTA);
            assert!(out.iter().all(|q| q.flags == 0
                && q.x0 >= 0.
                && q.x1 <= 108.
                && q.y0 >= 8.
                && q.y1 <= 120.));
        }
    }

    #[test]
    fn depth_and_sediment_control_distinct_optical_channels() {
        let water = |water_mu, sediment_suspended_mu| {
            water_light(EntropyCell {
                water_mu,
                sediment_suspended_mu,
                ..Default::default()
            })
        };
        assert!(water(180, 0)[1] > water(2800, 0)[1]);
        assert!(water(500, 300)[0] > water(500, 0)[0]);
        assert!(water(500, 300)[2] < water(500, 0)[2]);
    }

    #[test]
    fn skylight_is_world_anchored_and_bounded_across_wide_views() {
        let atlas = StudioAtlas::bake(9181).unwrap();
        let draw = |t: Tide, origin: [f32; 2], pitch: f32, tile| {
            let [x, y] = origin;
            let mut q = Vec::new();
            t.reflections(tile, [x, y, x + pitch, y + pitch], &atlas, [512; 2], &mut q);
            q
        };
        let t = Tide::new(9181, 32, 1., Age::Stillglass);
        let mut out = Vec::new();
        let mut compared = false;
        for y in 0..64 {
            for x in 0..64 {
                let tile = [x, y];
                if !compared {
                    let q = draw(t, [32., 32.], 80., tile);
                    if let Some(a) = q.first() {
                        let b = draw(t, [61., 83.], 160., tile)[0];
                        assert!(((a.x0 - 32.) / 80. - (b.x0 - 61.) / 160.).abs() < 0.0001);
                        assert!(((a.y0 - 32.) / 80. - (b.y0 - 83.) / 160.).abs() < 0.0001);
                        let c = draw(
                            Tide::new(9181, 33, 0., Age::Stillglass),
                            [32., 32.],
                            80.,
                            tile,
                        )[0];
                        assert_eq!((a.x0, a.y0, a.ta), (c.x0, c.y0, c.ta));
                        let rain = draw(
                            Tide::new(9181, 33, 0., Age::Veilrain),
                            [32., 32.],
                            80.,
                            tile,
                        )[0];
                        assert!(rain.ta < a.ta);
                        compared = true;
                    }
                }
                t.reflections(tile, [-11., 12., 80., 103.], &atlas, [90; 2], &mut out);
            }
        }
        assert!(compared);
        assert_eq!(out.len(), SUN_QUOTA);
        assert!(out
            .into_iter()
            .all(|q| q.x0 >= 0. && q.y0 >= 12. && q.x1 <= 80. && q.y1 <= 90.));
    }

    #[test]
    fn ship_reflection_only_falls_on_unfrozen_water() {
        let pane = [320; 2];
        let tide = Tide::new(33, 11, 0.75, Age::Amberwane);
        let hull = Drawing {
            bounds: [102., 88., 140., 144.],
            uv: [0.2, 0.1, 0.3, 0.2],
            color: [1.; 4],
        }
        .clipped(pane)
        .unwrap();
        let draw = |c| {
            let grid = super::super::TerrainGrid::new(16, 1, [0, 0, 16, 16], &mut |_, _| Some(c));
            tide.mirror(&hull, 144., &grid, [0.; 2], 32., pane)
        };
        let wet = EntropyCell {
            water_mu: 405,
            ..Default::default()
        };
        let bands = draw(wet);
        assert_eq!(bands.iter().flatten().count(), 4);
        assert!(bands.iter().flatten().all(|b| b.v1 < b.v0 && b.y0 >= 144.));
        for medium in [
            EntropyCell { ice_mu: 1, ..wet },
            EntropyCell { lava_mu: 1, ..wet },
            EntropyCell {
                burning: true,
                ..wet
            },
            EntropyCell {
                water_mu: 32,
                ..wet
            },
        ] {
            assert!(draw(medium).iter().all(Option::is_none));
        }
    }
    #[test]
    fn oversubscribed_shores_retain_the_same_cells_from_either_scan_direction() {
        let render = |reverse: bool| {
            let mut banks = Shoreline::default();
            for j in 0..36u16 {
                for i in 0..36u16 {
                    let [x, y] = if reverse { [35 - i, 35 - j] } else { [i, j] };
                    let (l, t) = (f32::from(x), f32::from(y));
                    let q = Drawing {
                        bounds: [l, t, l + 1., t + 1.],
                        uv: [0., 0., 1., 1.],
                        color: [1.; 4],
                    }
                    .clipped([36, 36])
                    .unwrap();
                    banks.offer(
                        [x, y],
                        if x % 2 == 0 {
                            F::SwellA
                        } else {
                            F::CurrentSouth
                        },
                        q,
                    );
                    banks.offer([x, y], F::Bank1, q);
                }
            }
            let mut out = Vec::new();
            assert_eq!(banks.ranks.len(), SHORE_QUOTA);
            assert!(banks.layers.iter().all(|(crest, _)| !*crest));
            banks.append(Vec::new(), Vec::new(), &mut out);
            assert_eq!(out.len(), SHORE_QUOTA);
            let mut cells = out
                .into_iter()
                .map(|q| (q.x0 as i32, q.y0 as i32))
                .collect::<Vec<_>>();
            cells.sort_unstable();
            cells
        };
        let cells = render(false);
        assert!(cells.iter().any(|&(_, y)| y == 0) && cells.iter().any(|&(_, y)| y == 35));
        assert_eq!(cells, render(true));
    }
}
