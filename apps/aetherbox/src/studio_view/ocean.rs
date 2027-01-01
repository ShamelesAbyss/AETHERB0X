// SPDX-License-Identifier: Apache-2.0
//! Shallow lenses, travelling swell and luminous plankton. A pure visual
//! projection of the sampled surface. These accents never count as actors.
use super::{Drawing, EntropyCell, LumenQuadInstance};
use crate::powers::Age;
use eidolith::worldforge::cosmogenesis::descriptor::hash_domain;
use std::f32::consts::TAU;

const MARINE_QUOTA: usize = 224;

/// Both water atlas materials have different albedos. Join them at the
/// hydraulic boundary (120), then attenuate red before green and blue.
pub(super) fn water_light(c: EntropyCell) -> [f32; 4] {
    let d = c.water_mu.min(4200) as f32;
    let (mut r, g, b) = if d < 120. {
        let t = d / 120.;
        (0.97 - 0.60 * t, 0.99 - 0.25 * t, 0.98 - 0.10 * t)
    } else {
        let shelf = 1. / (1. + (d - 120.) * 0.0042);
        let sea = 1. / (1. + (d - 120.) * 0.001);
        (
            0.16 + 0.75 * shelf,
            0.045 + 0.91 * sea,
            0.20 + 0.74 * sea.sqrt(),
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
}

impl Tide {
    pub(crate) fn new(seed: u64, tick: u64, progress: f32, age: Age) -> Self {
        let time = ((tick % 8000) as f32 + progress.clamp(0., 1.)) / 8.;
        Self {
            seed,
            time,
            wind: if age == Age::Veilrain { 1.7 } else { 1. },
            dusk: age == Age::Dusktide,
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
            let gain = (swell * 0.059 + light * 0.034) * self.wind;
            color[0] = (color[0] * (1. + gain)).min(1.);
            color[1] = (color[1] * (1. + gain)).min(1.);
            color[2] = (color[2] * (1. + gain * 0.63)).min(1.);
            uv[coord] = v + (b - v) * (offset(yy) + 0.046 * light);
        }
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
            let alpha = 0.18 + 0.26 * (0.5 + drift * 0.5);
            stroke(x, y, 0.42, h, [0.78, 0.99, 1., alpha]);
            stroke(
                x + 0.29,
                y - 1.2 * h,
                0.18,
                h,
                [0.86, 1., 0.99, alpha * 0.87],
            );
            stroke(
                x + 0.13,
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
}
