//! Watershed, ABJ preset 6. All heights, weather and drainage use integer
//! arithmetic. No overlay, runtime pumps or hidden state survive generation.
use super::{
    hash_domain, lattice_noise, EntropyCell, EntropyMaterial, DOMAIN_CLIMATE, DOMAIN_DECOR,
    DOMAIN_PROVINCES, DOMAIN_UPLIFT,
};
use std::{cmp::Reverse, collections::BinaryHeap};

fn coordinate(i: usize, n: usize) -> i32 {
    ((2 * i + 1) * 1024 / n) as i32 - 1024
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
struct Ground {
    rock: i32,
    rain: i32,
    grain: i32,
    surface: i32,
    depth: i32,
    // Excludes the ocean and its shelf. Includes tidal river mouths.
    fresh: bool,
}

/// Two warped, offset plates. Long faults lift broken ridges while the
/// shallow offshore gradient is cut by a much steeper continental slope.
fn uplift(fp: u64, n: usize) -> Vec<Ground> {
    let key = hash_domain(fp, DOMAIN_PROVINCES, 7, 0, 0, 0);
    let gap = 265 + ((key >> 8) & 255) as i32;
    let shift = ((key >> 16) & 511) as i32 - 255;
    let tilt = ((key >> 25) & 255) as i32 - 128;
    let mut land = Vec::with_capacity(n * n);
    for row in 0..n {
        for col in 0..n {
            let (x, y) = (coordinate(col, n), coordinate(row, n));
            let sample = |s, o| lattice_noise(fp, DOMAIN_UPLIFT, x, y, s, s, o) - 2048;
            let (mut u, mut v) = if key & 1 == 0 { (x, y) } else { (y, x) };
            u += sample(393, 71) / 10 + sample(135, 72) / 31 + tilt * v / 390;
            v += sample(362, 73) / 9 + sample(139, 74) / 30;
            let lens = |dx: i32, dy: i32, a, b| 148 - dx * dx / a - dy * dy / b;
            let base =
                lens(u + gap - 76, v + shift, 1650, 3740).max(lens(u - gap, v - shift, 1210, 2870));
            let coast = sample(324, 75) / 18 + sample(129, 76) / 37 + sample(61, 77) / 85;
            let grain = lattice_noise(fp, DOMAIN_DECOR, x, y, 59, 78, 7) - 2048;
            // Subside gradually on approaching the rim. A hard clip here
            // produces implausibly straight cliffs on wide northern plates.
            let shelf = |a: i32| (a.abs() - 681).max(0).pow(2) / 198;
            let h =
                (base + coast + grain / 160 - shelf(x) - shelf(y)).min(950 - x.abs().max(y.abs()));
            let ridge =
                (740 - (lattice_noise(fp, DOMAIN_UPLIFT, u, v, 360, 461, 78) - 2048).abs()).max(0);
            let rock = if h > 0 {
                // Spines break through the tree line only in the interior.
                let crest = h + ridge * (h - 78).clamp(0, 128) / 450;
                // Isolated spires qualify for the ETHELIA highland habitat.
                (crest + (crest - 323).max(0) * 8).min(1080)
            } else {
                (h / 3 - (-h - 78).max(0) / 2).clamp(-390, -1)
            };
            land.push(Ground {
                rock,
                grain,
                rain: lattice_noise(fp, DOMAIN_CLIMATE, x, y, 410, 318, 7) / 6,
                ..Ground::default()
            });
        }
    }
    // Rain shadows under the prevailing wind, recovering downwind or at sea.
    for row in land.chunks_exact_mut(n) {
        let mut barrier = 0;
        for x in 0..n {
            let p = &mut row[if key & 2 == 0 { x } else { n - 1 - x }];
            if p.rock < 0 {
                barrier = 0;
            }
            let climb = p.rock - barrier;
            p.rain = (p.rain + 65 + climb.clamp(-286, 90)).clamp(42, 805);
            barrier = p.rock.max(barrier - 1800 / n as i32).max(0);
        }
    }
    land
}

/// Priority flood on ENTROPY's four-neighbor lattice. The first encounter
/// from the lowest frontier identifies a minimum spill path. Queue order
/// also gives a topological sort, even across flats and enclosed basins.
fn drain(land: &mut [Ground], n: usize) {
    let mut heap = BinaryHeap::new();
    let mut downstream = vec![usize::MAX; land.len()];
    let mut order = Vec::with_capacity(land.len());
    let mut runoff = Vec::with_capacity(land.len());
    for (i, p) in land.iter().enumerate() {
        if i < n || i >= land.len() - n || i % n == 0 || i % n == n - 1 {
            downstream[i] = i;
            heap.push(Reverse((0, p.grain, i)));
        }
        runoff.push((p.rain + 160) as u32);
    }
    while let Some(Reverse((spill, _, i))) = heap.pop() {
        order.push(i);
        land[i].surface = spill;
        for j in neighbors(i, n) {
            if downstream[j] == usize::MAX {
                downstream[j] = i;
                heap.push(Reverse((spill.max(land[j].rock), land[j].grain, j)));
            }
        }
    }
    // A tributary conveys the rainfall of its entire upstream catchment.
    // Stop at salt water. Only cells connected to a rim by submerged
    // neighbors can have a non-positive spill level.
    for &i in order.iter().rev() {
        if land[i].surface > 0 {
            runoff[downstream[i]] += runoff[i];
        }
    }
    let threshold = 260 * n as u32;
    for &i in &order {
        let p = land[i];
        if p.surface == 0 {
            land[i].depth = -p.rock;
            continue;
        }
        let basin = p.surface - p.rock;
        let river = runoff[i] >= threshold;
        if !river && basin == 0 {
            continue;
        }
        // Erode channels to a stepped longitudinal profile. Lowland reaches
        // connect at sea level, highland pools drain over stone lips. Lower
        // the entire upstream lake when the river cuts through its sill.
        let outlet = land[downstream[i]].surface;
        let level = if basin > 0 {
            outlet
        } else {
            ((p.surface - 27).max(0) / 21 * 12).min(outlet + 24)
        };
        let incision = if river {
            let width = (runoff[i] / threshold).min(12) as i32;
            // A shallow lip at the end of a pool retains some water behind
            // it when the player lets the upper catchments dry out.
            if level > outlet {
                9
            } else {
                21 + 2 * width
            }
        } else {
            0
        };
        land[i].surface = level;
        land[i].depth = (level - p.rock).max(incision);
        land[i].fresh = land[i].depth > 0;
    }
}

pub(super) fn build(fp: u64, n: usize) -> Vec<EntropyCell> {
    let mut land = uplift(fp, n);
    drain(&mut land, n);
    land.iter()
        .enumerate()
        .map(|(i, p)| {
            let riverbank = neighbors(i, n).any(|j| land[j].fresh);
            let coast = neighbors(i, n).any(|j| !land[j].fresh && land[j].depth > 0);
            let wet = p.depth > 0;
            let h = if wet { p.surface - p.depth } else { p.rock };
            let lat = coordinate(i / n, n);
            let sun = 317 - lat * lat / 2900;
            let volcanic = !wet && (265..=355).contains(&h) && p.grain > 810 && lat.abs() < 455;
            let temp = if volcanic {
                320 + (p.grain - 810) / 15
            } else if wet && !p.fresh {
                236 - lat * lat / 4760
            } else {
                (sun - h.max(0) * 3 / 5 + p.grain / 92).max(-465)
            };
            let moisture = if wet {
                840
            } else {
                (p.rain + if riverbank { 255 } else { 0 } - (temp - 240).max(0)).clamp(40, 880)
            };
            let material = if wet {
                if p.fresh && h > 55 {
                    EntropyMaterial::Stone
                } else {
                    EntropyMaterial::Sand
                }
            } else if volcanic || h > 218 + p.grain / 36 {
                EntropyMaterial::Stone
            } else if !riverbank && ((coast && h < 48) || h < 7 || moisture < 116) {
                EntropyMaterial::Sand
            } else {
                EntropyMaterial::Soil
            };
            let canopy = if material == EntropyMaterial::Soil {
                (moisture + 58 + p.grain / 10 - (90 - temp).max(0) * 2).clamp(0, 935) as u16
            } else {
                0
            };
            let ice = if !wet && temp < -25 && h > 160 {
                (-temp - 25) as u32 * 3
            } else {
                0
            };
            EntropyCell {
                elevation_cm: h,
                water_mu: (p.depth * 10) as u32,
                ice_mu: ice,
                pressure_head: (h + p.depth) * 10,
                temp_d10: temp as i16,
                erodible_mass_mu: if material.is_erodible() {
                    (670 + p.grain / 5) as u32
                } else {
                    0
                },
                soil_moisture_mu: moisture as u16,
                vegetation_mu: canopy,
                fuel_mu: canopy / 2,
                material,
                ..EntropyCell::default()
            }
        })
        .collect()
}
