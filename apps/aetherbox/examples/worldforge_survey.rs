// SPDX-License-Identifier: Apache-2.0
// An offline terrain survey. This renders measured cells, without a camera,
// settlers, decorative sprites or hand-selected seeds. No slot is created.
// Run in apps/aetherbox with a fresh directory:
// cargo run --offline --locked --release --example worldforge_survey -- OUT
// Each sheet reads left to right, then top to bottom. The ordinary sheets
// use seeds 0 through 11. Review sheets show the closest two masks, fewest
// viable tiles, smallest main island and largest main island. Seed IDs are
// in closest.csv. The flat editor canvas is an intentional negative control.
use aetherbox::terrain::{build, Preset, Preset::*};
use eidolith::entropy::{EntropyCell as Cell, EntropyMaterial as Material};
use eidolith_prometheus::png::encode_rgba_png;
use std::{fmt::Write, fs, path::Path, time::Instant};

const FAMILIES: [Preset; 7] = [
    ShatteredSeas,
    DrownedCrown,
    WanderingContinents,
    RiverKingdoms,
    RiftCoast,
    Emberlands,
    BlankCanvas,
];
const REFERENCE: u64 = 13_762_283_057_876_645_407;

fn sample(c: Cell, mask: bool) -> [u8; 4] {
    let rgb = if mask {
        if c.water_mu > 0 {
            0x071828
        } else {
            0xf7f1dd
        }
    } else if c.water_mu > 0 {
        match c.water_mu {
            0..=90 => 0x58dad1,
            91..=230 => 0x239db7,
            231..=550 => 0x1974ac,
            551..=1400 => 0x174a80,
            _ => 0x0b2b51,
        }
    } else if c.lava_mu > 0 {
        0xff471c
    } else if c.ice_mu > 0 || c.temp_d10 < -15 && c.elevation_cm > 60 {
        0xedfaff
    } else if c.material == Material::Rubble {
        0x643b41
    } else if c.material.is_foundation() {
        if c.temp_d10 >= 320 {
            0xb45332
        } else if c.elevation_cm > 310 {
            0xa9afc6
        } else {
            0x706981
        }
    } else if c.material == Material::Sand {
        0xf0c17c
    } else {
        match c.vegetation_mu {
            0..=150 => 0xb8a86a,
            151..=322 => 0xa9c76d,
            323..=450 => 0x79b854,
            451..=545 => 0x439649,
            _ => 0x216649,
        }
    };
    [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255]
}

fn sheet(out: &Path, name: &str, maps: &[Vec<Cell>], n: usize, cols: usize) {
    let zoom = (192 / n).max(1);
    let pitch = zoom * n + 6;
    let (w, h) = (
        cols * pitch + 6,
        ((maps.len() + cols - 1) / cols) * pitch + 6,
    );
    for (kind, mask) in [("terrain", false), ("silhouette", true)] {
        let mut pixels = [14, 29, 42, 255].repeat(w * h);
        for (k, map) in maps.iter().enumerate() {
            assert_eq!(map.len(), n * n);
            let (left, top) = (6 + (k % cols) * pitch, 6 + (k / cols) * pitch);
            for (i, &cell) in map.iter().enumerate() {
                let color = sample(cell, mask);
                for y in 0..zoom {
                    let a = ((top + (i / n) * zoom + y) * w + left + (i % n) * zoom) * 4;
                    for px in pixels[a..a + zoom * 4].chunks_exact_mut(4) {
                        px.copy_from_slice(&color);
                    }
                }
            }
        }
        fs::write(
            out.join(format!("{name}-{kind}.png")),
            encode_rgba_png(w as u32, h as u32, &pixels),
        )
        .unwrap();
    }
}

fn adjacent(i: usize, n: usize) -> impl Iterator<Item = usize> {
    [
        (i >= n).then(|| i - n),
        (i + n < n * n).then_some(i + n),
        (i % n > 0).then(|| i - 1),
        (i % n + 1 < n).then_some(i + 1),
    ]
    .into_iter()
    .flatten()
}

// Four-neighbor connected components. Keep one ID per tile so that a
// crossing separates two masses, not just opposite banks of one inlet.
fn components(bits: &[bool], n: usize) -> (Vec<usize>, Vec<Vec<usize>>) {
    let mut ids = vec![usize::MAX; bits.len()];
    let mut groups = Vec::new();
    for (i, &on) in bits.iter().enumerate() {
        if !on || ids[i] != usize::MAX {
            continue;
        }
        let mut q = vec![i];
        ids[i] = groups.len();
        let mut k = 0;
        while k < q.len() {
            for j in adjacent(q[k], n) {
                if bits[j] && ids[j] == usize::MAX {
                    ids[j] = groups.len();
                    q.push(j);
                }
            }
            k += 1;
        }
        groups.push(q);
    }
    (ids, groups)
}

// Breadth-first distances. A double sweep is a lower bound on the true
// diameter, not a promise that a caravan can traverse a given route.
fn distances(start: &[usize], allowed: &[bool], n: usize) -> Vec<usize> {
    let mut d = vec![usize::MAX; n * n];
    let mut q = start.to_vec();
    for &i in start {
        d[i] = 0;
    }
    let mut k = 0;
    while k < q.len() {
        let i = q[k];
        for j in adjacent(i, n) {
            if allowed[j] && d[j] == usize::MAX {
                d[j] = d[i] + 1;
                q.push(j);
            }
        }
        k += 1;
    }
    d
}

fn rim(i: usize, n: usize) -> bool {
    i < n || i >= n * (n - 1) || i % n == 0 || i % n == n - 1
}

fn center(points: &[usize], n: usize) -> (f64, f64) {
    let (x, y) = points
        .iter()
        .fold((0, 0), |(x, y), i| (x + i % n, y + i / n));
    (
        x as f64 / points.len() as f64,
        y as f64 / points.len() as f64,
    )
}

// A diagnostic for the old circular lagoon: concentric inner and outer
// shorelines with little radial variation. Other natural basins are allowed.
fn radial_cv(points: &[usize], n: usize, origin: (f64, f64)) -> f64 {
    if points.is_empty() {
        return 1.;
    }
    let dist = points
        .iter()
        .map(|&i| ((i % n) as f64 - origin.0).hypot((i / n) as f64 - origin.1));
    let mean = dist.clone().sum::<f64>() / points.len() as f64;
    if mean <= 0. {
        return 1.;
    }
    (dist.map(|r| (r - mean).powi(2)).sum::<f64>() / points.len() as f64).sqrt() / mean
}

fn describe(cells: &[Cell], n: usize) -> (String, usize, usize) {
    let dry: Vec<_> = cells.iter().map(|c| c.water_mu == 0).collect();
    let wet: Vec<_> = dry.iter().map(|&x| !x).collect();
    let (mass, mut land) = components(&dry, n);
    let (_, water) = components(&wet, n);
    land.sort_by_key(|p| std::cmp::Reverse(p.len()));
    let count: usize = land.iter().map(Vec::len).sum();
    let largest = land[0].len();
    let major = land.iter().filter(|g| g.len() >= n * n / 100).count();
    let isolated = land.iter().filter(|g| g.len() == 1).count();
    let mut basins = vec![];
    let mut outer = vec![];
    for group in &water {
        if group.iter().any(|&i| rim(i, n)) {
            outer.extend(
                group
                    .iter()
                    .copied()
                    .filter(|&i| adjacent(i, n).any(|j| dry[j])),
            );
        } else {
            basins.push(group);
        }
    }
    let enclosed: usize = basins.iter().map(|g| g.len()).sum();
    let ring = basins.iter().any(|b| {
        if b.len() < n * n / 24 {
            return false;
        }
        let origin = center(b, n);
        let inner: Vec<_> = b
            .iter()
            .copied()
            .filter(|&i| adjacent(i, n).any(|j| dry[j]))
            .collect();
        radial_cv(&inner, n, origin) < 0.105 && radial_cv(&outer, n, origin) < 0.105
    });
    // The legacy 3x3 pattern varies island areas, so test alignment of
    // centroids with the grid rather than comparing individual radii.
    let mut bins = [0u8; 9];
    let mut aligned = true;
    for g in land.iter().take(9) {
        let (x, y) = center(g, n);
        let u = (x + 0.5) * 3. / n as f64;
        let v = (y + 0.5) * 3. / n as f64;
        aligned &= (u.fract() - 0.5).abs() <= 0.30 && (v.fract() - 0.5).abs() <= 0.30;
        bins[u as usize + 3 * v as usize] += 1;
    }
    let grid = major == 9 && bins == [1; 9] && aligned;
    let coast: usize = (0..n * n)
        .filter(|&i| dry[i])
        .map(|i| adjacent(i, n).filter(|&j| wet[j]).count())
        .sum();
    let crossings = (0..n * n)
        .filter(|&i| {
            wet[i]
                && !rim(i, n)
                && [(i - 1, i + 1), (i - n, i + n)]
                    .iter()
                    .any(|&(a, b)| dry[a] && dry[b] && mass[a] != mass[b])
        })
        .count();
    let gap = if land.len() > 1 {
        let d = distances(&land[0], &wet, n);
        land[1]
            .iter()
            .flat_map(|&i| adjacent(i, n))
            .map(|i| d[i])
            .filter(|&d| d != usize::MAX)
            .min()
            .map_or(-1, |v| v as i32)
    } else {
        -1
    };
    let walk: Vec<_> = cells
        .iter()
        .map(|c| {
            c.water_mu == 0
                && c.lava_mu == 0
                && c.ice_mu == 0
                && c.material.is_solid()
                && !c.burning
                && c.elevation_cm <= 340
        })
        .collect();
    let (_, paths) = components(&walk, n);
    let route = paths.iter().max_by_key(|g| g.len()).map_or(0, |g| {
        let a = distances(&[g[0]], &walk, n);
        let b = distances(&[*g.iter().max_by_key(|&&j| a[j]).unwrap()], &walk, n);
        g.iter().map(|&i| b[i]).max().unwrap()
    });
    // Terrain screen, independent of the actual choice of founder species.
    let mut viable = 0;
    let mut sites = Vec::<(usize, usize)>::new();
    for (i, c) in cells.iter().enumerate() {
        let (x, y) = (i % n, i / n);
        if x < 2
            || y < 2
            || x >= n - 2
            || y >= n - 2
            || !walk[i]
            || c.vegetation_mu < 100
            || !(0..=400).contains(&c.temp_d10)
            || adjacent(i, n).filter(|&j| walk[j]).count() < 3
        {
            continue;
        }
        viable += 1;
        if sites.len() < 4
            && sites
                .iter()
                .all(|&(a, b)| x.abs_diff(a) + y.abs_diff(b) >= 8)
        {
            sites.push((x, y));
        }
    }
    let lava = cells.iter().filter(|c| c.lava_mu > 0).count();
    let forest = cells
        .iter()
        .filter(|c| c.water_mu == 0 && c.vegetation_mu > 450)
        .count();
    let shoals = cells
        .iter()
        .filter(|c| c.water_mu > 0 && c.vegetation_mu > 0)
        .count();
    let reefs = cells
        .iter()
        .filter(|c| c.water_mu > 0 && c.material == Material::Stone && c.vegetation_mu > 0)
        .count();
    let masses = land.len();
    let largest_share = largest as f64 / count as f64;
    let coast_ratio = coast as f64 / (count as f64).sqrt();
    let enclosed_count = basins.len();
    let spaced = sites.len();
    let fields = format!(
        "{count},{masses},{major},{isolated},{largest},{largest_share:.5},{gap},\
         {coast},{coast_ratio:.4},{enclosed_count},{enclosed},{crossings},{viable},\
         {spaced},{route},{forest},{lava},{shoals},{reefs},{grid},{ring}"
    );
    (fields, viable, largest)
}

// Every square symmetry, encoded as transpose (4), reverse x (1), reverse
// y (2), applied in that order to the second member of each pair.
fn masks(cells: &[Cell], n: usize) -> [Vec<u64>; 8] {
    assert_eq!(n * n % 64, 0);
    let mut result = std::array::from_fn(|_| vec![0; n * n / 64]);
    for (i, cell) in cells.iter().enumerate() {
        if cell.water_mu > 0 {
            continue;
        }
        for (t, bits) in result.iter_mut().enumerate() {
            let (x, y) = if t & 4 == 0 {
                (i % n, i / n)
            } else {
                (i / n, i % n)
            };
            let u = if t & 1 == 0 { x } else { n - 1 - x };
            let v = if t & 2 == 0 { y } else { n - 1 - y };
            let j = v * n + u;
            bits[j / 64] |= 1 << (j % 64);
        }
    }
    result
}

fn main() {
    let folder = std::env::args_os()
        .nth(1)
        .expect("Pass a fresh output directory");
    let out = Path::new(&folder);
    fs::create_dir(out).unwrap();
    let refs: Vec<_> = [
        (9181, Watershed),
        (REFERENCE, Archipelago),
        (REFERENCE, Ring),
        (9181, RiverKingdoms),
        (REFERENCE, ShatteredSeas),
        (REFERENCE, DrownedCrown),
    ]
    .into_iter()
    .map(|(s, p)| build(s, p, 64))
    .collect();
    sheet(out, "old-and-new", &refs, 64, 3);
    let header = "family,side,seed,land,masses,major,singletons,largest,largest_share,sea_gap,\
                  coast,coast_ratio,basins,enclosed,crossings,viable,four_spaced,walk,forest,\
                  vents,shoals,reefs,grid,circle";
    assert!(
        describe(&refs[1], 64).0.ends_with(",true,false"),
        "grid control"
    );
    assert!(
        describe(&refs[2], 64).0.ends_with(",false,true"),
        "circular rim control"
    );
    let mut examples = format!("{header}\n");
    for (j, p) in [
        Watershed,
        Archipelago,
        Ring,
        RiverKingdoms,
        ShatteredSeas,
        DrownedCrown,
    ]
    .into_iter()
    .enumerate()
    {
        writeln!(
            examples,
            "{p:?},64,{},{}",
            if j % 3 == 0 { 9181 } else { REFERENCE },
            describe(&refs[j], 64).0
        )
        .unwrap();
    }
    fs::write(out.join("reference.csv"), examples).unwrap();
    let mut survey = format!("{header},build_us\n");
    let mut pairs = String::from(
        "family,side,first,second,transform,different_cells,percent,below_ten_percent,\
         fewest_sites_seed,smallest_main_seed,largest_main_seed\n",
    );
    for preset in FAMILIES {
        for n in [64usize, 96, 128, 256] {
            let mut seen: Vec<Vec<u64>> = Vec::new();
            let mut closest = (usize::MAX, 0, 0, 0);
            let mut close = 0;
            let mut low = (usize::MAX, 0);
            let mut small = (usize::MAX, 0);
            let mut large = (0, 0);
            let mut maps = Vec::new();
            for seed in 0..100 {
                let timer = Instant::now();
                let map = build(seed, preset, n as u16);
                let elapsed = timer.elapsed().as_micros();
                let (metrics, sites, main) = describe(&map, n);
                low = low.min((sites, seed));
                small = small.min((main, seed));
                large = large.max((main, seed));
                writeln!(survey, "{preset:?},{n},{seed},{metrics},{elapsed}").unwrap();
                let sym = masks(&map, n);
                for (a, other) in seen.iter().enumerate() {
                    let (diff, index) = sym
                        .iter()
                        .enumerate()
                        .map(|(t, v)| {
                            let delta: usize = v
                                .iter()
                                .zip(other)
                                .map(|(x, y)| (x ^ y).count_ones() as usize)
                                .sum();
                            (delta, t)
                        })
                        .min()
                        .unwrap();
                    closest = closest.min((diff, a as u64, seed, index));
                    if diff * 10 < n * n {
                        close += 1;
                    }
                }
                let [bits, ..] = sym;
                seen.push(bits);
                if seed < 12 {
                    maps.push(map);
                }
            }
            sheet(out, &format!("{preset:?}-{n}"), &maps, n, 4);
            let (diff, a, b, t) = closest;
            writeln!(
                pairs,
                "{preset:?},{n},{a},{b},{t},{diff},{:.4},{close},{},{},{}",
                100. * diff as f64 / (n * n) as f64,
                low.1,
                small.1,
                large.1
            )
            .unwrap();
            let cases = [a, b, low.1, small.1, large.1].map(|s| build(s, preset, n as u16));
            sheet(out, &format!("{preset:?}-{n}-review"), &cases, n, 5);
            println!("{preset:?} {n} · closest {a}/{b} differs in {diff} cells, {close} below 10%, minimum viable sites {}",low.0);
        }
    }
    fs::write(out.join("terrain.csv"), survey).unwrap();
    fs::write(out.join("closest.csv"), pairs).unwrap();
}
