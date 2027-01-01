// SPDX-License-Identifier: Apache-2.0
//! Worldforge v1. Integer plate geometry, spill elevations and weather all
//! resolve to ordinary ENTROPY cells. No runtime state or random stream is
//! shared with founders, critters, the camera, or a subsequent preview.
mod plates;

use super::{
    hash_domain, lattice_noise, EntropyCell, EntropyMaterial, Preset, DOMAIN_CLIMATE, DOMAIN_DECOR,
    DOMAIN_PROVINCES, DOMAIN_UPLIFT,
};
use std::{cmp::Reverse, collections::BinaryHeap};

const DRAINAGE: u64 = 0x7761746572736864;
const RECIPE: u64 = 0x77666f7267650001;

fn coord(i: usize, n: usize) -> i32 {
    ((i * 2 + 1) * 1024 / n) as i32 - 1024
}

fn neighbors(i: usize, n: usize) -> impl Iterator<Item = usize> {
    [
        (i >= n).then(|| i - n),
        (i % n > 0).then(|| i - 1),
        (i % n + 1 < n).then_some(i + 1),
        (i + n < n * n).then_some(i + n),
    ]
    .into_iter()
    .flatten()
}

#[derive(Default, Clone, Copy)]
struct Site {
    bed: i32,
    ridge: i32,
    depth: i32,
    rain: i32,
    grain: i32,
    fresh: bool,
    vent: bool,
}

/// Rain rides in from any cardinal direction. The highest barrier upwind
/// casts a shadow that decays over distance and resets over open water.
fn wind(land: &mut [Site], n: usize, key: u64) {
    for j in 0..n {
        let mut barrier = 0;
        for col in 0..n {
            let k = if key & 1 == 0 { col } else { n - 1 - col };
            let p = &mut land[if key & 2 == 0 { j * n + k } else { k * n + j }];
            if p.bed < 0 {
                barrier = 0;
            }
            p.rain = (p.rain + (p.bed - barrier).clamp(-240, 120)).clamp(45, 825);
            barrier = p.bed.max(barrier - 1780 / n as i32).max(0);
        }
    }
}

/// Priority flood over the same four edges that carry water in ENTROPY.
/// Every inland cell gets a downstream parent, even on flats. Summing in
/// reverse spill order merges tributaries before sizing the channels.
fn drain(land: &mut [Site], n: usize, family: Preset, key: u64) {
    let mut frontier = BinaryHeap::new();
    let mut parent = vec![usize::MAX; land.len()];
    let mut order = Vec::with_capacity(land.len());
    let mut head = vec![0; land.len()];
    let mut flux = Vec::with_capacity(land.len());
    let tie = |i: usize| hash_domain(key, DRAINAGE, 0, (i % n) as i32, (i / n) as i32, 0) as u32;
    for i in 0..land.len() {
        let p = land[i];
        flux.push(p.rain as u32 + 105);
        if p.bed <= 0 {
            land[i].depth = -p.bed;
            parent[i] = i;
            if neighbors(i, n).any(|j| land[j].bed > 0) {
                frontier.push(Reverse((0, tie(i), i)));
            }
        }
    }
    while let Some(Reverse((spill, _, i))) = frontier.pop() {
        for j in neighbors(i, n) {
            if parent[j] == usize::MAX {
                parent[j] = i;
                head[j] = spill.max(land[j].bed);
                frontier.push(Reverse((head[j], tie(j), j)));
            }
        }
        if land[i].bed > 0 {
            order.push(i);
        }
    }
    for &i in order.iter().rev() {
        flux[parent[i]] += flux[i];
    }
    let base = match family {
        Preset::RiverKingdoms => 112,
        Preset::ShatteredSeas => 410,
        Preset::Emberlands => 325,
        _ => 260,
    };
    let threshold = (base + (key % (base as u64 / 2)) as u32) * n as u32;
    for &i in &order {
        let level = head[i];
        let outlet = head[parent[i]];
        let pool = level - land[i].bed;
        let river = flux[i] >= threshold;
        // Fill tiny wind-scoured sinks with sediment. Keep deeper basins as
        // real lakes. Carve to a non-increasing surface towards the mouth.
        if !river && pool < 14 {
            land[i].bed = level;
            continue;
        }
        let waterline = if pool > 0 {
            outlet
        } else {
            ((level - 15).max(0) / 14 * 11).min(outlet + 20)
        };
        let incision = if !river {
            0
        } else if waterline > outlet {
            10
        } else {
            16 + 3 * (flux[i] / threshold).min(12) as i32
        };
        let p = &mut land[i];
        head[i] = waterline;
        p.depth = incision.max(waterline - p.bed);
        p.bed = waterline - p.depth;
        p.fresh = p.depth > 0;
    }
    // Branch substantial lowland mouths into adjacent tidal flats. Both
    // outlets meet the same sea level and become ordinary flowing cells.
    if family == Preset::RiverKingdoms {
        for &i in &order {
            if !land[i].fresh || head[i] != 0 || flux[i] < 2 * threshold {
                continue;
            }
            let arm = neighbors(i, n)
                .filter(|&j| {
                    land[j].depth == 0
                        && land[j].bed < 22
                        && neighbors(j, n).any(|k| land[k].depth > 0 && !land[k].fresh)
                })
                .min_by_key(|&j| land[j].bed);
            if let Some(j) = arm {
                land[j].bed = -8;
                land[j].depth = 8;
                land[j].fresh = true;
            }
        }
    }
}

/// A few real hot vents in high dry rock. Keep the remaining peaks cool
/// enough for mineral grazers and leave the lower catchments arable.
fn volcanism(land: &mut [Site], n: usize, key: u64) {
    let mut summits: Vec<usize> = Vec::new();
    for _ in 0..2 + key % 4 {
        let Some((i, _)) = land
            .iter()
            .enumerate()
            .filter(|(i, p)| {
                p.depth == 0
                    && p.bed > 160
                    && summits
                        .iter()
                        .all(|&j| (i % n).abs_diff(j % n) + (i / n).abs_diff(j / n) > n / 6)
            })
            .max_by_key(|(_, p)| p.bed + p.grain / 45)
        else {
            break;
        };
        summits.push(i);
        land[i].vent = true;
    }
}

// AGC1 allows 100 million units of water plus ice. Leave six million
// units for later edits. Preserve the entire shelf, ice and waterlines.
// A tile has liquid or ice (at most 1,305), never both. Even on a 256²
// map the protected portion cannot exceed 1,410 × 65,536 = 92,405,760.
const WATER_BUDGET: u64 = 94_000_000;
const SHELF: u32 = 1_410;

fn fit_water_budget(cells: &mut [EntropyCell]) {
    let total: u64 = cells.iter().map(EntropyCell::total_h2o).sum();
    if total <= WATER_BUDGET {
        return;
    }
    let deep: u64 = cells
        .iter()
        .map(|c| u64::from(c.water_mu.saturating_sub(SHELF)))
        .sum();
    let remaining = WATER_BUDGET - (total - deep);
    for c in cells.iter_mut().filter(|c| c.water_mu > SHELF) {
        // Round down to whole centimeters and raise the bed by precisely
        // the removed depth. The existing pressure head remains correct.
        let cm = u64::from((c.water_mu - SHELF) / 10);
        let kept = SHELF + (cm * remaining / deep) as u32 * 10;
        c.elevation_cm += ((c.water_mu - kept) / 10) as i32;
        c.water_mu = kept;
    }
}

pub(super) fn build(fp: u64, family: Preset, n: usize) -> Vec<EntropyCell> {
    if family == Preset::BlankCanvas {
        return vec![
            EntropyCell {
                elevation_cm: 10,
                pressure_head: 100,
                material: EntropyMaterial::Soil,
                erodible_mass_mu: 600,
                ..EntropyCell::default()
            };
            n * n
        ];
    }
    let key = hash_domain(fp, RECIPE, family.domain(), 0, 0, 0);
    let weather = hash_domain(key, DOMAIN_CLIMATE, 0, 0, 0, 0);
    let mut land = plates::uplift(key, family, n);
    wind(&mut land, n, weather);
    drain(&mut land, n, family, hash_domain(key, DRAINAGE, 0, 0, 0, 0));
    let ember = family == Preset::Emberlands;
    if ember {
        volcanism(&mut land, n, key);
    }
    let mut cells: Vec<_> = land
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let h = p.bed;
            let wet = p.depth > 0;
            let coast = neighbors(i, n).any(|j| land[j].depth > 0 && !land[j].fresh);
            let bank = neighbors(i, n).any(|j| land[j].fresh);
            let hot = !wet && neighbors(i, n).any(|j| land[j].vent);
            let latitude = coord(i / n, n) + ((weather >> 4) % 377) as i32 - 188;
            let sun = if ember { 347 } else { 302 } - latitude * latitude / 3480;
            let temp = if p.vent {
                // Heat a vent to 750 °C, below the AGC1 ceiling of 800 °C.
                7_500
            } else if hot {
                364
            } else if wet {
                (sun - 35).clamp(28, 285)
            } else {
                let cooling = if ember {
                    h.max(0) / 4
                } else {
                    h.max(0) * 3 / 5
                };
                (sun - cooling + p.grain / 107).clamp(-460, 410)
            };
            let moisture = if wet {
                850
            } else {
                (p.rain + if bank { 270 } else { 0 } + if coast { 60 } else { 0 }
                    - (temp - 225).max(0))
                .clamp(45, 940)
            };
            let reef = wet
                && p.depth <= 34
                && !p.fresh
                && temp >= 185
                && p.grain
                    > if family == Preset::ShatteredSeas {
                        300
                    } else {
                        995
                    };
            let material = if ember && !wet && !p.vent && !hot && h > 300 && p.grain > 175 {
                EntropyMaterial::Rubble
            } else if reef || p.vent || hot || h > 213 + p.grain / 45 {
                EntropyMaterial::Stone
            } else if wet || (!bank && ((coast && h < 20) || moisture < 115)) {
                EntropyMaterial::Sand
            } else {
                EntropyMaterial::Soil
            };
            // Underwater growth is forage, never tinder. Warmer shoals and
            // sheltered river margins are richer than exposed deep water.
            let growth = if wet {
                let light = (76 - p.depth).clamp(0, 64);
                let roots = if reef {
                    360
                } else if p.fresh {
                    160
                } else {
                    0
                };
                let bed = (temp + roots + p.grain / 4 - 80).clamp(0, 780);
                (light * bed / 64) as u16
            } else if material == EntropyMaterial::Soil {
                (moisture + 46 + p.grain / 11 - (70 - temp).max(0) * 2).clamp(0, 930) as u16
            } else {
                0
            };
            EntropyCell {
                elevation_cm: h,
                water_mu: (p.depth * 10) as u32,
                pressure_head: (h + p.depth) * 10,
                ice_mu: if !wet && temp < -25 && h > 150 {
                    (-temp - 25) as u32 * 3
                } else {
                    0
                },
                lava_mu: if p.vent { 480 } else { 0 },
                temp_d10: temp as i16,
                erodible_mass_mu: if material.is_erodible() {
                    (670 + p.grain / 5) as u32
                } else {
                    0
                },
                soil_moisture_mu: moisture as u16,
                vegetation_mu: growth,
                fuel_mu: if wet { 0 } else { growth / 2 },
                material,
                ..EntropyCell::default()
            }
        })
        .collect();
    fit_water_budget(&mut cells);
    cells
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground_checkpoint::{decode_ground, encode_ground};
    use eidolith::{
        chronos::{ChronosConfig, ChronosWorld},
        entropy::{EdgePolicy, EntropyGeometry, EntropyWorld},
    };

    #[test]
    fn hot_vents_and_deep_seas_round_trip_native_ground() {
        for (family, seed, side) in [
            (Preset::Emberlands, 0, 64),
            (Preset::Emberlands, 91, 256),
            (Preset::ShatteredSeas, 57, 256),
        ] {
            let cells = crate::terrain::build(seed, family, side);
            assert!(cells.iter().map(EntropyCell::total_h2o).sum::<u64>() <= WATER_BUDGET);
            if family == Preset::Emberlands {
                assert!(cells.iter().any(|c| c.lava_mu > 0 && c.temp_d10 >= 7_000));
            }
            let n = i32::from(side);
            let mut surface = EntropyWorld::new(
                n,
                n,
                EntropyGeometry::TopDownPlanar,
                EdgePolicy::ClosedReflective,
                256,
            )
            .unwrap();
            for (i, c) in cells.into_iter().enumerate() {
                assert_eq!(c.pressure_head, c.elevation_cm * 10 + c.water_mu as i32);
                surface.set_cell(i as i32 % n, i as i32 / n, c).unwrap();
            }
            let clock = ChronosWorld::new(ChronosConfig::standard(seed)).unwrap();
            let encoded = encode_ground(side, seed, &surface, &clock).unwrap();
            let restored = decode_ground(&encoded, side, seed).unwrap();
            assert_eq!(
                encode_ground(side, seed, &restored.surface, &restored.clock).unwrap(),
                encoded
            );
        }
    }
}
