// SPDX-License-Identifier: Apache-2.0
//! Light and ground cover derived from the visible physical terrain.
use super::settlement::hash;
use crate::{studio::StudioFrame as F, studio_view::StudioOverlay};
use eidolith::entropy::EntropyCell;

pub(crate) fn wet_ground(c: &EntropyCell) -> bool {
    c.material.is_solid()
        && (1..=32).contains(&c.water_mu)
        && c.lava_mu == 0
        && c.ice_mu == 0
        && !c.burning
}

/// Low frequency variation across several cells. Both sides of a horizontal
/// seam share the same zenith and the same transmitted light.
pub(crate) fn light(
    [x, y]: [u16; 2],
    stride: u16,
    k: F,
    wet: bool,
    north: &mut [f32; 4],
    south: &mut [f32; 4],
) {
    let x = f32::from(x);
    let y = f32::from(y);
    for (line, col) in [(y, north), (y + f32::from(stride), south)] {
        let warm =
            0.5 + 0.26 * (0.17 * x + 0.21 * line).sin() + 0.24 * (0.39 * line - 0.11 * x).cos();
        let gain = match k {
            F::Meadow => [1.03 + 0.31 * warm, 1.13 + 0.09 * warm, 1.12 - 0.32 * warm],
            F::Woodland => [1.13 + 0.45 * warm, 1.18 + 0.15 * warm, 1.17 - 0.32 * warm],
            F::DeepWater => [0.54 + 0.14 * warm, 1.06 + 0.1 * warm, 1.27],
            F::Shallows => [0.75, 1.12, 1.15],
            F::Sand => [1.16, 1.10, 1.05],
            _ => [1.; 3],
        };
        for i in 0..3 {
            let filter = if wet { [0.73, 0.92, 1.08][i] } else { 1. };
            col[i] = (col[i] * gain[i] * filter).min(1.)
        }
    }
}

pub(crate) fn detail(
    [x, y]: [u16; 2],
    c: EntropyCell,
    pitch: f32,
    tree_odds: usize,
    breeze: f32,
) -> Option<StudioOverlay> {
    if c.burning || pitch < 4.5 {
        return None;
    }
    let h = hash(x, y);
    let odds = h >> 16;
    let scatter = ((h >> 5) & 31) as f32 / 31.;
    let mut tint = [1.; 4];
    let (frame, size) = match F::terrain(&c) {
        F::Woodland if c.vegetation_mu >= 440 && (odds as usize) < tree_odds => {
            let frame = if c.temp_d10 < 35 || c.elevation_cm > 170 {
                F::Cedar
            } else if c.soil_moisture_mu > 550 {
                if h % 4 == 1 {
                    F::Cypress
                } else {
                    F::Osier
                }
            } else {
                match h % 15 {
                    0 => F::Cherry,
                    1 | 2 => F::CopperBeech,
                    3 => F::Cypress,
                    4 | 5 => F::Cedar,
                    _ => F::Crown,
                }
            };
            tint = [
                0.85 + 0.15 * scatter,
                0.88 + 0.12 * scatter,
                1. - 0.15 * scatter,
                1.,
            ];
            (frame, 1.11 + 0.70 * scatter + breeze)
        }
        F::Snow | F::Stone if c.elevation_cm >= 170 && odds < 16000 => {
            tint = [0.83 + scatter * 0.17, 0.89 + scatter * 0.11, 1., 1.];
            (F::Crag, 1.30 + 1.18 * scatter)
        }
        F::Stone if odds < 4200 => (F::Crag, 0.55 + 0.27 * scatter),
        F::Sand if pitch > 18. && c.vegetation_mu > 0 && odds < 6500 => (F::DuneGrass, 0.89),
        F::Meadow if pitch > 12. && c.vegetation_mu > 0 && odds < 8000 => (
            if h % 4 == 0 { F::Bloom } else { F::Tuft },
            0.55 + scatter * 0.58 + breeze,
        ),
        F::Shallows if wet_ground(&c) && pitch > 9. && odds < 28000 => {
            tint = [0.69, 0.96, 1., 0.54 + breeze * 4.];
            (F::Ripple, 0.68)
        }
        F::DeepWater | F::Shallows if pitch >= 8. && odds < 6600 && c.water_mu > 32 => {
            let sparkle = ((breeze * 32. + 0.15).clamp(0., 1.)).powi(3);
            tint = [0.91, 1., 1., 0.20 + sparkle * 0.76];
            if h & 3 == 0 {
                (F::SunStar, 0.35 + sparkle * 0.56)
            } else {
                (F::Ripple, 0.67 + sparkle * 0.33)
            }
        }
        _ => return None,
    };
    Some(StudioOverlay {
        frame,
        motion: None,
        moving: false,
        phase: 0,
        feet: [
            f32::from(x) + 0.32 + ((h >> 1) & 15) as f32 * 0.024,
            f32::from(y) + 0.57 + ((h >> 10) & 15) as f32 * 0.026,
        ],
        size_tiles: size,
        facing_left: frame == F::Crag && h & 1 == 1,
        tint,
        stable_id: (8u64 << 60) | (u64::from(y) << 16) | u64::from(x),
    })
}
