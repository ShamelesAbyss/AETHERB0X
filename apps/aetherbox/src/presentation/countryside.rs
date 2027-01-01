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
            F::Woodland => [1.03 + 0.32 * warm, 1.13 + 0.12 * warm, 1.12 - 0.23 * warm],
            F::DeepWater => [0.92 + 0.06 * warm, 1.01 + 0.05 * warm, 0.99],
            F::Shallows => [0.93, 1.05, 1.02],
            F::Sand => [1.11, 1.08, 1.04],
            _ => [1.; 3],
        };
        for i in 0..3 {
            let filter = if wet { [0.73, 0.92, 1.08][i] } else { 1. };
            col[i] = (col[i] * gain[i] * filter).min(1.)
        }
    }
}

/// A bounded sample of the whole viewport. The north half of a lush world
/// must not exhaust the tree budget before its southern mountains are seen.
/// Ranking is independent of camera origin, animation phase and frame rate.
#[derive(Default)]
pub(crate) struct Landmarks(Vec<(u32, [u16; 2], StudioOverlay)>);

impl Landmarks {
    pub(crate) const LIMIT: usize = 520;

    fn prune(&mut self) {
        if self.0.len() > Self::LIMIT {
            self.0
                .select_nth_unstable_by_key(Self::LIMIT, |&(rank, tile, _)| (rank, tile));
            self.0.truncate(Self::LIMIT);
        }
    }

    pub(crate) fn offer(&mut self, tile: [u16; 2], art: StudioOverlay) {
        let [x, y] = tile;
        // Water already has waves and highlights on its underlying surface.
        // Preserve taller landmarks before spending spare slots on ripples.
        let rank = hash(x ^ 0xc39b, y ^ 0x75d4)
            >> match art.frame {
                F::Ripple | F::SunStar => 0,
                F::DuneGrass | F::Scree => 1,
                _ => 3,
            };
        self.0.push((rank, tile, art));
        if self.0.len() == 2 * Self::LIMIT {
            self.prune();
        }
    }

    pub(crate) fn finish(mut self) -> impl Iterator<Item = ([u16; 2], StudioOverlay)> {
        self.prune();
        self.0.sort_unstable_by_key(|&(_, [x, y], _)| (y, x));
        self.0.into_iter().map(|(_, tile, o)| (tile, o))
    }
}

#[cfg(test)]
mod coverage {
    use super::*;
    #[test]
    fn dense_relief_reaches_every_quadrant_in_depth_order() {
        let cloud = |reverse: bool| {
            let mut set = Landmarks::default();
            for n in 0..64 * 64 {
                let i = if reverse { 4095 - n } else { n };
                let tile = [i % 64, i / 64];
                let [x, y] = tile;
                set.offer(
                    tile,
                    StudioOverlay {
                        frame: if y < 32 { F::Crown } else { F::Summit },
                        motion: None,
                        moving: false,
                        phase: 0,
                        feet: [f32::from(x) + 0.5, f32::from(y) + 0.5],
                        size_tiles: 1.,
                        facing_left: false,
                        tint: [1.; 4],
                        stable_id: u64::from(i),
                    },
                );
                assert!(set.0.len() < Landmarks::LIMIT * 2);
            }
            set.finish().map(|([x, y], _)| (y, x)).collect::<Vec<_>>()
        };
        let visible = cloud(false);
        assert_eq!(visible.len(), Landmarks::LIMIT);
        assert_eq!(visible, cloud(true));
        assert!(visible.windows(2).all(|p| p[0] < p[1]));
        let mut quadrants = [0; 4];
        for (y, x) in visible {
            quadrants[usize::from(y / 32 * 2 + x / 32)] += 1;
        }
        assert!(quadrants.into_iter().all(|count| count > 80));
    }
}

pub(crate) fn detail(
    seed: u64,
    [x, y]: [u16; 2],
    c: EntropyCell,
    pitch: f32,
    tree_odds: usize,
    breeze: f32,
) -> Option<StudioOverlay> {
    if c.burning || pitch < 4.5 {
        return None;
    }
    // Cell choice depends on live terrain and the world, independent of
    // the device's cached atlas seed.
    let key = (seed as u32) ^ ((seed >> 32) as u32).rotate_left(11);
    let h = hash(x ^ key as u16, y ^ (key >> 16) as u16);
    let odds = h >> 16;
    let scatter = ((h >> 5) & 31) as f32 / 31.;
    let mut tint = [1.; 4];
    let (frame, size) = match F::terrain(&c) {
        F::Woodland if c.vegetation_mu >= 440 && (odds as usize) < tree_odds => {
            let frame = if c.temp_d10 < 35 || c.elevation_cm > 170 {
                if c.temp_d10 < 0 {
                    F::Timberline
                } else if h % 3 == 0 {
                    F::FirGroup
                } else {
                    F::Cedar
                }
            } else if c.soil_moisture_mu > 550 {
                if h % 4 == 2 {
                    F::Mangrove
                } else if h % 4 == 1 {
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
                    6 => F::RedMaple,
                    7 | 8 => F::OldOak,
                    9 => F::FirGroup,
                    _ => F::Crown,
                }
            };
            tint = [
                0.85 + 0.15 * scatter,
                0.88 + 0.12 * scatter,
                1. - 0.15 * scatter,
                1.,
            ];
            (frame, 1.18 + 0.85 * scatter + breeze)
        }
        F::Snow | F::Stone if c.elevation_cm >= 170 && odds < 20700 => {
            tint = [0.83 + scatter * 0.17, 0.89 + scatter * 0.11, 1., 1.];
            let icy = c.ice_mu > 0 || c.temp_d10 < 0;
            let prominence = ((c.elevation_cm - 170) as f32 / 520.).min(1.);
            (
                if icy && h % 5 != 1 {
                    F::Glacier
                } else if icy {
                    F::Summit
                } else if h % 3 == 0 {
                    F::Crag
                } else {
                    F::Summit
                },
                1.43 + 1.2 * scatter + 1.2 * prominence,
            )
        }
        F::Stone if odds < 6400 => (F::Scree, 0.81 + 0.63 * scatter),
        F::Sand if pitch > 18. && c.vegetation_mu > 0 && odds < 6500 => (F::DuneGrass, 0.89),
        F::Meadow if pitch > 12. && c.vegetation_mu > 0 && odds < 5500 => {
            tint = [0.65, 0.97, 0.68, 0.9];
            (F::DuneGrass, 0.55 + scatter * 0.58 + breeze)
        }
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
        facing_left: false,
        tint,
        stable_id: (8u64 << 60) | (u64::from(y) << 16) | u64::from(x),
    })
}

/// A bank can only be cast by an adjacent real, solid shore. A separate
/// glint follows falling hydraulic head. This never advances fluid state.
pub(crate) struct WaterDetail {
    pub frame: F,
    pub flip: [bool; 2],
    pub rect: [f32; 4],
    pub alpha: f32,
}

pub(crate) fn littoral(
    [x, y]: [u16; 2],
    cell: EntropyCell,
    phase: f32,
    sample: impl Fn(i32, i32) -> Option<EntropyCell>,
) -> [Option<WaterDetail>; 2] {
    if cell.water_mu <= 32 || cell.ice_mu != 0 || cell.lava_mu != 0 || cell.burning {
        return [None, None];
    }
    let dry = |n: EntropyCell| {
        n.material.is_solid() && n.water_mu <= 32 && n.lava_mu == 0 && n.ice_mu == 0 && !n.burning
    };
    let head = |n: EntropyCell| i64::from(n.elevation_cm) * 10 + i64::from(n.water_mu);
    let mut face = 0usize;
    let mut slope = 0;
    let mut dir = [0, 0];
    for (index, (a, b)) in [(0, -1), (1, 0), (0, 1), (-1, 0)].into_iter().enumerate() {
        let Some(n) = sample(a, b) else { continue };
        if dry(n) {
            face |= 1 << index;
        }
        if n.water_mu > 32 && n.ice_mu == 0 && n.lava_mu == 0 && !n.burning {
            let drop = head(cell) - head(n);
            if drop > slope {
                slope = drop;
                dir = [a, b];
            }
        }
    }
    let salt = hash(x, y);
    let cycle = (phase + (salt & 255) as f32 / 256.).fract();
    let pulse = 4. * cycle * (1. - cycle);
    let mut bank = None;
    if face != 0 {
        bank = Some(WaterDetail {
            frame: F::ALL[F::Bank1 as usize + face - 1],
            flip: [false, false],
            rect: [0., 0., 1., 1.],
            alpha: 0.75 + 0.15 * pulse,
        });
    } else if let Some((a, b)) = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
        .into_iter()
        .find(|&(a, b)| sample(a, b).is_some_and(dry))
    {
        bank = Some(WaterDetail {
            frame: F::FoamCorner,
            flip: [a > 0, b > 0],
            rect: [0., 0., 1., 1.],
            alpha: 0.52 + 0.18 * pulse,
        });
    }
    let [dx, dy] = dir;
    let line = if face.count_ones() == 1 {
        // A breaker travels inward along the normal of a real dry bank.
        // Neighbors on one shore have a short phase lag along the coast.
        let east_west = face & 10 != 0;
        let along = f32::from(if east_west { y } else { x });
        let wave = (phase + along * 0.103).fract();
        let energy = 4. * wave * (1. - wave);
        let start = 0.26 * (1. - wave);
        let end = start + 0.30;
        let (l, r) = if face & 6 != 0 {
            (1. - end, 1. - start)
        } else {
            (start, end)
        };
        Some(WaterDetail {
            frame: if east_west {
                F::CurrentEast
            } else {
                F::CurrentSouth
            },
            flip: [face == 8, face == 1],
            rect: if east_west {
                [l, 0., r, 1.]
            } else {
                [0., l, 1., r]
            },
            alpha: energy * 0.86,
        })
    } else if slope > 3 && (salt >> 9) % 4 != 0 {
        let t = (cycle - 0.5) * 0.43;
        let cx = 0.5 + dx as f32 * t;
        let cy = 0.5 + dy as f32 * t;
        Some(WaterDetail {
            frame: if dx != 0 {
                F::CurrentEast
            } else {
                F::CurrentSouth
            },
            flip: [dx < 0, dy < 0],
            rect: [cx - 0.31, cy - 0.31, cx + 0.31, cy + 0.31],
            alpha: pulse * (0.26 + 0.14 * slope.min(64) as f32 / 64.),
        })
    } else if face == 0 && (salt >> 14) % 7 == 0 {
        let t = cycle * 0.20;
        Some(WaterDetail {
            frame: if salt & 1 == 1 { F::SwellA } else { F::SwellB },
            flip: [salt & 4 == 4, false],
            rect: [0.10, t, 0.90, t + 0.8],
            alpha: 0.45 * pulse,
        })
    } else {
        None
    };
    [bank, line]
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shore_and_current_track_hydraulic_neighbors_and_freeze() {
        let water = EntropyCell {
            water_mu: 210,
            ..Default::default()
        };
        let land = EntropyCell {
            material: eidolith::entropy::EntropyMaterial::Soil,
            ..Default::default()
        };
        let neighbors = |a, b| match (a, b) {
            (0, -1) | (-1, 0) => Some(land),
            (1, 0) => Some(EntropyCell {
                water_mu: 90,
                ..water
            }),
            _ => Some(water),
        };
        let coord = (0..16).find(|&x| (hash(x, 1) >> 9) % 4 != 0).unwrap();
        let [bank, line] = littoral([coord, 1], water, 0., neighbors);
        assert_eq!(bank.unwrap().frame, F::Bank9);
        let line = line.unwrap();
        assert_eq!(line.frame, F::CurrentEast);
        assert!(!line.flip[0]);
        let next = littoral([coord, 1], water, 0.35, neighbors);
        assert_ne!(next[1].as_ref().unwrap().rect, line.rect);
        assert!(littoral(
            [coord, 1],
            EntropyCell { ice_mu: 1, ..water },
            0.1,
            neighbors
        )
        .iter()
        .all(Option::is_none));
        assert!(littoral([coord, 1], land, 0.2, neighbors)
            .iter()
            .all(Option::is_none));
        let shore = littoral([coord, 1], water, 0.2, |a, b| {
            if a == 1 && b == 1 {
                Some(land)
            } else {
                None
            }
        });
        assert_eq!(shore[0].as_ref().unwrap().flip, [true, true]);
    }

    #[test]
    fn breaker_rolls_toward_the_adjacent_bank_without_crossing_it() {
        let water = EntropyCell {
            water_mu: 440,
            ..Default::default()
        };
        let rock = EntropyCell {
            material: eidolith::entropy::EntropyMaterial::Stone,
            ..Default::default()
        };
        for dir in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let at = |phase| {
                let [_, wave] = littoral([0, 0], water, phase, |x, y| {
                    Some(if (x, y) == dir { rock } else { water })
                });
                let wave = wave.unwrap();
                assert!(wave.rect.into_iter().all(|k| (0. ..=1.).contains(&k)));
                assert_eq!(
                    wave.frame,
                    if dir.0 == 0 {
                        F::CurrentSouth
                    } else {
                        F::CurrentEast
                    }
                );
                wave.rect[0] * dir.0 as f32 + wave.rect[1] * dir.1 as f32
            };
            assert!(at(0.75) > at(0.15));
        }
    }
}
