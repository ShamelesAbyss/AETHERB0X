// SPDX-License-Identifier: Apache-2.0
//! Worldforge v1. The atlas and the game install the same recorded, tick-zero
//! candidate. No camera, renderer, slot, clock or mutable RNG enters a decision.
use super::{boundary, Command, Journal, Preset, Receipt, World};
use aetherbox::{bestiary::Kind, civilizations::Culture, dominion::heraldry};

fn mix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}
const SITES: u64 = 0xed09_311d_4201_8221;
const WILD: u64 = 0x9625_71ed_ab87_5203;
const TITLES: u64 = 0xb623_8761_f85d_aebc;

fn neighbors(i: usize, n: usize) -> impl Iterator<Item = usize> {
    let x = i % n;
    [
        (x > 0).then(|| i - 1),
        (x + 1 < n).then_some(i + 1),
        (i >= n).then(|| i - n),
        (i + n < n * n).then_some(i + n),
    ]
    .into_iter()
    .flatten()
}
fn at(i: usize, n: usize) -> (u16, u16) {
    ((i % n) as u16, (i / n) as u16)
}
fn components(land: &[bool], n: usize) -> (Vec<usize>, Vec<usize>) {
    let mut labels = vec![0; land.len()];
    let mut sizes = vec![0];
    let mut stack = Vec::new();
    for start in 0..land.len() {
        if !land[start] || labels[start] != 0 {
            continue;
        }
        let id = sizes.len();
        sizes.push(0);
        labels[start] = id;
        stack.push(start);
        while let Some(i) = stack.pop() {
            sizes[id] += 1;
            for j in neighbors(i, n) {
                if land[j] && labels[j] == 0 {
                    labels[j] = id;
                    stack.push(j);
                }
            }
        }
    }
    (labels, sizes)
}
struct Site {
    i: usize,
    port: bool,
    base: i32,
    grove: i32,
    ridge: i32,
    water: i32,
    heat: i16,
}
fn settle(w: &mut World, j: &mut Journal, family: Preset) -> Option<()> {
    let n = w.side() as usize;
    let key = mix(w.seed() ^ SITES);
    let cells: Vec<_> = (0..n * n)
        .map(|i| {
            let (x, y) = at(i, n);
            w.cell(x, y).unwrap()
        })
        .collect();
    let dry: Vec<_> = cells
        .iter()
        .map(|c| {
            c.material.is_solid()
                && !c.burning
                && c.lava_mu == 0
                && c.ice_mu == 0
                && c.water_mu == 0
                && c.temp_d10 <= 400
        })
        .collect();
    let (basin, areas) = components(&dry, n);
    let mut sites = Vec::new();
    let mut local = Vec::with_capacity(25);
    for (i, c) in cells.iter().enumerate() {
        if !dry[i] || areas[basin[i]] < 20 {
            continue;
        }
        // A dry beach can support a hall if there is real food and wood
        // on foot behind it. Shallow water alone does not qualify as a port.
        let (x, y) = at(i, n);
        let port = w.has_harbor(x, y);
        if !port && c.vegetation_mu < 65 {
            continue;
        }
        // Count resources on foot. A grove across the inlet is out of reach.
        local.clear();
        local.push(i);
        let (mut border, mut scanned) = (1, 0);
        for _ in 0..3 {
            for k in scanned..border {
                for p in neighbors(local[k], n) {
                    if dry[p] && !local.contains(&p) {
                        local.push(p);
                    }
                }
            }
            scanned = border;
            border = local.len();
        }
        if local.len() < 10 {
            continue;
        }
        let mut water = 0;
        let mut food = 0;
        let mut ridge = 0;
        let mut grove = 0;
        for &p in &local {
            let q = cells[p];
            if neighbors(p, n).any(|k| cells[k].water_mu > 32) {
                water += 1;
            }
            if q.vegetation_mu >= 180 {
                grove += 1;
            }
            if q.material.is_foundation() || q.elevation_cm > c.elevation_cm + 50 {
                ridge += 1;
            }
            if q.vegetation_mu >= 80 && q.soil_moisture_mu >= 140 {
                food += 1;
            }
        }
        if food < 3 || grove == 0 {
            continue;
        }
        let base = food.min(15) * 2
            + grove.min(6) * 2
            + water.min(5) * 5
            + ridge.min(4) * 3
            + local.len() as i32
            + (mix(key ^ i as u64) % 32) as i32;
        sites.push(Site {
            i,
            port,
            base,
            grove,
            ridge,
            water,
            heat: c.temp_d10,
        });
    }
    // A visible, habitable shore makes a better landing than an isolated
    // beach. Survey nearby sites only. This confers no knowledge or pact.
    let mut ports = vec![false; n * n];
    for s in &sites {
        ports[s.i] = s.port;
    }
    let mut straits = std::collections::BTreeMap::<usize, Vec<usize>>::new();
    for s in sites.iter().filter(|s| s.port) {
        let (x, y) = at(s.i, n);
        let last = n as u16 - 1;
        for v in y..=(y + 20).min(last) {
            let radius = 20 - (v - y);
            for u in x.saturating_sub(radius)..=(x + radius).min(last) {
                let k = v as usize * n + u as usize;
                if k <= s.i || !ports[k] || basin[k] == basin[s.i] || x.abs_diff(u) + v - y < 7 {
                    continue;
                }
                if w.harbor_sight((x, y), (u, v)) {
                    straits.entry(s.i).or_default().push(k);
                    straits.entry(k).or_default().push(s.i);
                }
            }
        }
    }
    let mut peoples = Culture::ALL.to_vec();
    if key % 3 != 0 || n > 64 {
        peoples.push(Culture::Rivetkin);
    }
    let extra = (mix(key) % 3) as usize + n / 80;
    for k in 0..extra {
        peoples.push(Culture::DOMINION[(mix(key ^ 0x977a ^ k as u64) % 5) as usize]);
    }
    peoples.sort_by_key(|c| mix(key ^ 0xc35b ^ *c as u64));
    let mut homes = Vec::<usize>::new();
    let mut occupied = vec![false; n * n];
    for (rank, culture) in peoples.into_iter().enumerate() {
        let salt = mix(key ^ 0xe511 ^ rank as u64);
        let mut choices = Vec::new();
        for s in &sites {
            if s.heat > culture.traits().heat_limit {
                continue;
            }
            let (x, y) = at(s.i, n);
            let d = homes
                .iter()
                .map(|&idx| {
                    let (u, v) = at(idx, n);
                    i32::from(x.abs_diff(u) + y.abs_diff(v))
                })
                .min();
            if d.is_some_and(|k| k < 7) {
                continue;
            }
            let affinity = match culture {
                Culture::Verdant => s.grove.min(12) * 2,
                Culture::Stonekin => s.ridge.min(5) * 6,
                Culture::Dawnfolk => s.water.min(5) * 4,
                Culture::Emberborn => i32::from(s.heat) / 13,
                _ => (s.water + s.ridge).min(7) * 3,
            };
            let contact = if homes.iter().any(|&k| basin[k] == basin[s.i]) {
                12
            } else if s.water > 0 {
                8
            } else {
                0
            };
            let spread = d.map_or(0, |k| (k.min(14) * 6) - (k - 25).max(0));
            let shore = if s.port {
                let coast = match family {
                    Preset::ShatteredSeas | Preset::RiftCoast => 17,
                    Preset::WanderingContinents | Preset::DrownedCrown => 9,
                    _ => 3,
                };
                coast
                    + match straits.get(&s.i) {
                        Some(peers) if peers.iter().any(|&k| occupied[k]) => 89,
                        Some(_) => 55,
                        None => 0,
                    }
            } else {
                0
            };
            let score =
                s.base + affinity + contact + shore + spread + (mix(salt ^ s.i as u64) % 34) as i32;
            choices.push((score, s.i));
        }
        // Only command acceptance can found a realm. The live territorial
        // planner has final say even on a site that looks promising here.
        let mut best = std::collections::BinaryHeap::from(choices);
        while let Some((_, i)) = best.pop() {
            let (x, y) = at(i, n);
            if matches!(
                j.commit(w, Command::Found { x, y, culture }),
                Ok(Receipt::Found(_))
            ) {
                homes.push(i);
                occupied[i] = true;
                break;
            }
        }
    }
    if homes.len() < 4 {
        return None;
    }
    // Habitat patches, never a requested global census. Independent survey
    // rolls vary occupancy. Several connected tiles are needed for a family.
    let life = mix(w.seed() ^ WILD);
    let mut grazers = vec![false; n * n];
    for kind in Kind::ALL {
        let domain = mix(life ^ kind as u64);
        let mut candidates = Vec::new();
        for (i, c) in cells.iter().enumerate() {
            if occupied[i] || !kind.suitable(*c) {
                continue;
            }
            let suited = match kind {
                Kind::AbyssShoal => c.vegetation_mu > 12,
                Kind::VerdantStag => c.vegetation_mu > 240,
                Kind::LanternMycelith => c.soil_moisture_mu >= 360 && c.vegetation_mu > 100,
                Kind::CrystalGrazer => c.material.is_foundation(),
                Kind::AetherDrift => c.elevation_cm > 95 && c.water_mu == 0,
                Kind::GloomStalker => neighbors(i, n).any(|p| grazers[p]),
            };
            if suited {
                candidates.push(i);
            }
        }
        let scale = [130, 180, 90, 100, 245, 12][kind as usize];
        let count = (candidates.len() + ((domain % scale as u64) as usize)) / scale;
        let mut in_patch = vec![false; n * n];
        for &idx in &candidates {
            in_patch[idx] = true;
        }
        let mut picks = std::collections::BinaryHeap::from(
            candidates
                .into_iter()
                .map(|i| (mix(domain ^ i as u64), i))
                .collect::<Vec<_>>(),
        );
        let mut patches = 0;
        while patches < count {
            let Some((roll, i)) = picks.pop() else {
                break;
            };
            if occupied[i] {
                continue;
            }
            let mut patch = vec![i];
            for p in neighbors(i, n) {
                if in_patch[p] && !occupied[p] {
                    patch.push(p);
                }
            }
            let predators = kind == Kind::GloomStalker;
            if predators {
                let (x, y) = at(i, n);
                let mut prey = 0;
                for v in y.saturating_sub(4)..=(y + 4).min(n as u16 - 1) {
                    for u in x.saturating_sub(4)..=(x + 4).min(n as u16 - 1) {
                        let k = v as usize * n + u as usize;
                        if grazers[k] && basin[k] == basin[i] {
                            prey += 1;
                        }
                    }
                }
                if prey < 5 {
                    continue;
                }
            } else if patch.len() < 3 {
                continue;
            }
            let group = if predators {
                1
            } else {
                2 + (roll % 3) as usize
            };
            for &idx in patch.iter().take(group) {
                let (x, y) = at(idx, n);
                if matches!(
                    j.commit(w, Command::Spawn { x, y, kind }),
                    Ok(Receipt::Spawn(_))
                ) {
                    occupied[idx] = true;
                    grazers[idx] = matches!(kind, Kind::VerdantStag | Kind::LanternMycelith);
                }
            }
            patches += 1;
        }
    }
    Some(())
}

pub(super) fn prepare(seed: u64, flags: u32, side: u32) -> Option<(World, Journal)> {
    if flags & !(0x4000 | 0x800 | 0x200 | 255) != 0x2500 || !matches!(side, 64 | 96 | 128 | 256) {
        return None;
    }
    let index = (flags & 255).checked_sub(10)?;
    let preset = *[
        Preset::ShatteredSeas,
        Preset::DrownedCrown,
        Preset::WanderingContinents,
        Preset::RiverKingdoms,
        Preset::RiftCoast,
        Preset::Emberlands,
        Preset::BlankCanvas,
    ]
    .get(index as usize)?;
    let populated = flags & 0x200 != 0;
    if populated && preset == Preset::BlankCanvas {
        return None;
    }
    let (independent, peaceful) = (flags & 0x4000 == 0, flags & 0x800 != 0);
    let mut world = World::new_dominion(seed, preset, side as u16, peaceful, independent).ok()?;
    let mut journal =
        Journal::new_dominion(seed, preset, side as u16, peaceful, independent).ok()?;
    if populated {
        settle(&mut world, &mut journal, preset)?;
    }
    let _ = world.take_sound_events();
    Some((world, journal))
}
fn name(seed: u64, id: u32) -> String {
    let key = mix(seed ^ TITLES ^ mix(u64::from(id)));
    let first = [
        "Vel", "Mir", "Oth", "Nim", "Thal", "Ash", "Oro", "Ael", "Lum", "Cae", "Ys", "Dun", "Fen",
        "Sol", "Ryn", "Bel", "Cor", "Ith", "Oss", "Lir", "Ker", "Ul", "Eir", "Val", "Sar", "Ten",
        "Mar", "Cal", "Ar", "Is", "Nor", "Sel",
    ];
    let join = [
        "a", "in", "or", "e", "an", "ae", "u", "i", "ys", "am", "il", "en", "o", "ur", "ir", "el",
    ];
    let end = [
        "ria", "th", "wen", "dor", "vale", "mar", "na", "nis", "reth", "mere", "da", "ra", "nor",
        "lia", "sse", "lin", "ros", "thys", "din", "lan", "ris", "veil", "ven", "tin", "fal",
        "ren", "los", "wyn", "va", "das", "riel", "nd",
    ];
    format!(
        "{}{}{}",
        first[key as usize & 31],
        join[(key >> 5) as usize & 15],
        end[(key >> 9) as usize & 31]
    )
}
fn word(out: &mut Vec<u8>, v: u32) {
    out.extend(v.to_le_bytes());
}
fn label(out: &mut Vec<u8>, s: &str) {
    word(out, s.len() as u32);
    out.extend(s.as_bytes());
}
fn chart(w: &World, id: u32) -> Vec<u8> {
    let n = w.side() as usize;
    let cells: Vec<_> = (0..n * n)
        .map(|i| {
            let (x, y) = at(i, n);
            w.cell(x, y).unwrap()
        })
        .collect();
    let land: Vec<_> = cells.iter().map(|c| c.water_mu == 0).collect();
    let (_, sizes) = components(&land, n);
    let total = sizes.iter().sum::<usize>();
    let masses = sizes.len() - 1;
    let detail = format!(
        "{} landmass{} · {}% land",
        masses,
        if masses == 1 { "" } else { "es" },
        (total * 100 + n * n / 2) / (n * n)
    );
    let mut out = b"WFA1".to_vec();
    word(&mut out, n as u32);
    word(&mut out, w.bestiary().individuals().len() as u32);
    word(&mut out, w.civilizations().towns().len() as u32);
    label(&mut out, &name(w.seed() ^ (u64::from(w.side()) << 32), id));
    label(&mut out, &detail);
    for (i, c) in cells.iter().enumerate() {
        let shore = neighbors(i, n).any(|k| land[k] != land[i]);
        let tint = if c.lava_mu > 0 {
            0xff6b35
        } else if c.ice_mu > 0 || c.temp_d10 < 0 {
            0xe2efe6
        } else if !land[i] {
            if shore && c.water_mu < 420 {
                0xbcf2dc
            } else if shore {
                0x63d7cb
            } else {
                match c.water_mu {
                    0..=240 => 0x36abae,
                    241..=670 => 0x207798,
                    671..=1300 => 0x164e78,
                    1301..=2100 => 0x123759,
                    _ => 0x0b2446,
                }
            }
        } else if c.material.is_foundation() {
            if c.elevation_cm > 285 {
                0xd6c7ac
            } else {
                0x948788
            }
        } else if c.vegetation_mu > 540 {
            0x216450
        } else if c.vegetation_mu > 360 {
            0x488755
        } else if c.vegetation_mu > 210 {
            0x83a45a
        } else if c.vegetation_mu > 90 {
            0xbabb70
        } else if shore {
            0xffdf93
        } else {
            0xd59f5e
        };
        let north = if i < n {
            c.elevation_cm
        } else {
            cells[i - n].elevation_cm
        };
        let west = if i % n == 0 {
            north
        } else {
            cells[i - 1].elevation_cm
        };
        let slope = if land[i] {
            ((2 * c.elevation_cm - west - north) / 3).clamp(-42, 44)
        } else {
            0
        };
        let noise = (mix(w.seed() ^ i as u64) % 9) as i32 - 4;
        let tone = |q: i32| ((q & 255) + slope + noise).clamp(0, 255) as u32;
        word(
            &mut out,
            0xff000000 | tone(tint >> 16) << 16 | tone(tint >> 8) << 8 | tone(tint),
        );
    }
    for t in w.civilizations().towns() {
        for v in [
            u32::from(t.x),
            u32::from(t.y),
            0xff000000 | heraldry(w.seed(), t.id).primary,
            w.civilizations().population(t.id) as u32,
        ] {
            word(&mut out, v);
        }
        label(&mut out, &w.town_name(t.id).unwrap_or_default());
        label(
            &mut out,
            w.town_lineage(t.id).map_or(t.culture.name(), |l| l.name()),
        );
    }
    out
}

/// # Safety
/// The caller owns a writable, exclusive buffer of at least cap bytes.
/// Failure leaves it unmodified. No pointer to the candidate escapes.
#[no_mangle]
pub unsafe extern "C" fn ab_android_forge_preview(
    seed: u64,
    preset: u32,
    side: u32,
    out: *mut u8,
    cap: usize,
) -> usize {
    boundary(0, || {
        if out.is_null() || cap < 16 {
            return 0;
        }
        let Some((w, _)) = prepare(seed, preset, side) else {
            return 0;
        };
        let bytes = chart(&w, preset & 255);
        if bytes.len() > cap {
            return 0;
        }
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
        }
        bytes.len()
    })
}

#[cfg(test)]
mod tests;
