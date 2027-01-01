// SPDX-License-Identifier: Apache-2.0
//! Integer relief stamps. The seed controls how boughs divide and where
//! stone fractures. All detail is baked into the existing 32 px cells.
use super::*;

fn grain(seed: u32, x: i32, y: i32) -> i32 {
    let n = seed ^ (x as u32).wrapping_mul(0x7feb352d) ^ (y as u32).wrapping_mul(0x846ca68b);
    ((n ^ (n >> 14)).wrapping_mul(0x9e3779b9) >> 24) as i32
}

type Ramp = [Color; 6];
const PINE: Ramp = [0x142e40, 0x194750, 0x25665c, 0x408667, 0x7cb774, 0xcbd982];

impl Pen {
    fn mark(&mut self, x: i32, y: i32, c: Color) {
        if (1..=30).contains(&x) && (1..=30).contains(&y) {
            self.dot(x, y, c);
        }
    }

    pub(super) fn tree(&mut self, k: F, seed: u32) {
        if matches!(k, F::Timberline | F::FirGroup) {
            self.fir(7, 24, 15, 5, seed, k == F::Timberline);
            self.fir(24, 25, 19, 6, seed ^ 31, k == F::Timberline);
            self.fir(15, 27, 26, 8, seed ^ 73, k == F::Timberline);
            return;
        }
        if matches!(k, F::Cedar | F::Cypress) {
            self.fir(16, 27, 26, if k == F::Cedar { 11 } else { 6 }, seed, false);
            return;
        }
        let ramp = match k {
            F::Cherry => [0x492b4a, 0x804261, 0xb35673, 0xe3878d, 0xffb89d, 0xffedd1],
            F::CopperBeech => [0x4a2d39, 0x8c4433, 0xc56331, 0xde9136, 0xffc962, 0xffed9a],
            F::Osier => [0x133944, 0x1e554f, 0x427458, 0x75994d, 0xb2bf61, 0xece795],
            F::Mangrove => [0x133842, 0x175255, 0x247760, 0x46a169, 0x8dc877, 0xdfdf80],
            F::RedMaple => [0x4b2a42, 0x773343, 0xa64247, 0xd95843, 0xf38c57, 0xffcd7c],
            F::OldOak => [0x142f3a, 0x1d514a, 0x387048, 0x668f46, 0x9eb850, 0xe6dc79],
            _ => [0x163a41, 0x225944, 0x368149, 0x70a748, 0xaac954, 0xe6e87d],
        };
        let salt = seed ^ ((k as u32).wrapping_mul(0xc2b2ae35));
        let root = if k == F::Mangrove { 21 } else { 24 };
        let lean = grain(salt, 0, 1) % 5 - 2;
        for side in [-1, 1] {
            self.line(16, root + 1, 16 + side * 5, 27, DARK);
            self.line(16, root, 16 + side * 4, 26, BEAM);
            if k == F::Mangrove {
                self.line(16, 20, 16 + side * 9, 24, DARK);
                self.line(16 + side * 9, 24, 16 + side * 10, 27, BEAM);
            }
        }
        for i in -2..=2 {
            self.line(
                16 + i,
                root + 1,
                15 + i + lean,
                12,
                match i {
                    -1 => WOOD,
                    0 => BEAM,
                    _ => DARK,
                },
            );
        }
        for (x, y) in [(7, 14), (10, 10), (23, 9), (26, 16)] {
            self.line(16, 21, x, y, DARK);
            self.line(16, 20, x, y - 1, BEAM);
        }
        // Negative space between hanging sprays exposes forked branches.
        // Each species has its own balance, spread and leading bough.
        let boughs: &[(i32, i32, i32, i32)] = match k {
            F::OldOak => &[
                (17, 17, 7, 6),
                (8, 17, 6, 5),
                (24, 14, 6, 5),
                (15, 11, 8, 6),
                (7, 9, 6, 4),
                (24, 8, 5, 4),
                (14, 6, 7, 4),
            ],
            F::Cherry => &[
                (15, 16, 7, 5),
                (8, 15, 6, 5),
                (22, 15, 7, 5),
                (23, 10, 5, 4),
                (11, 10, 7, 5),
                (17, 7, 6, 5),
            ],
            F::Osier => &[
                (18, 15, 8, 6),
                (7, 15, 5, 5),
                (25, 14, 5, 5),
                (8, 10, 5, 5),
                (21, 9, 6, 6),
                (14, 7, 6, 5),
            ],
            F::Mangrove => &[
                (8, 15, 6, 4),
                (21, 15, 6, 5),
                (15, 12, 7, 4),
                (9, 9, 6, 4),
                (23, 10, 6, 4),
                (15, 7, 6, 4),
            ],
            F::RedMaple => &[
                (16, 18, 6, 5),
                (10, 16, 7, 4),
                (23, 14, 6, 4),
                (15, 12, 6, 5),
                (10, 9, 5, 4),
                (19, 8, 5, 6),
            ],
            F::CopperBeech => &[
                (17, 17, 7, 6),
                (9, 16, 6, 4),
                (21, 13, 6, 6),
                (11, 10, 6, 6),
                (16, 7, 5, 5),
            ],
            _ => &[
                (16, 18, 7, 5),
                (9, 15, 6, 5),
                (23, 14, 6, 6),
                (15, 12, 6, 5),
                (10, 9, 5, 5),
                (20, 8, 6, 5),
                (15, 6, 5, 4),
            ],
        };
        for &(x, y, r, h) in boughs {
            let a = x + grain(salt, x, y) % 3 - 1;
            let b = y + grain(salt, y, x) % 3 - 1;
            self.leaves([a, b], [r, h], ramp, salt);
            if k == F::Osier && (a < 11 || a > 19) {
                for dx in [-3, -1, 1, 3] {
                    let n = grain(salt, a + dx, b);
                    let end = (b + 5 + n % 9).min(26);
                    for py in b..=end {
                        let shade = if py == end {
                            1
                        } else if (py + n) % 4 == 0 {
                            4
                        } else if dx < 0 {
                            3
                        } else {
                            2
                        };
                        self.mark(a + dx, py, ramp[shade]);
                    }
                }
            }
        }
    }

    fn leaves(&mut self, [cx, cy]: [i32; 2], [w, h]: [i32; 2], ramp: Ramp, salt: u32) {
        for y in -h - 1..=h + 1 {
            for x in -w - 1..=w + 1 {
                let (a, b) = (cx + x, cy + y);
                let edge = grain(salt, (a + b / 2) / 2, b / 2);
                let lobe = grain(salt ^ 173, (a - b / 3) / 3, b / 3);
                let fine = grain(salt ^ 35, a, b);
                let d = x * x * 100 / (w * w) + y * y * 100 / (h * h);
                if d > 68 + edge / 5 + fine / 16 {
                    continue;
                }
                let sun = -x * 31 / w - y * 46 / h + lobe / 8 + edge / 13 - d / 5;
                let shade = match sun {
                    ..=-20 => 0,
                    -19..=0 => 1,
                    1..=20 => 2,
                    21..=42 => 3,
                    43..=59 => 4,
                    _ => 5,
                };
                // Small paired highlights break the edge of a larger leaf mass.
                let fleck = usize::from(fine > 219 && d < 84 && sun > 4);
                self.mark(a, b, ramp[(shade + fleck).min(5)]);
            }
        }
    }

    fn fir(&mut self, x: i32, base: i32, h: i32, width: i32, salt: u32, frost: bool) {
        let root = base - h;
        self.line(x, base, x, root + 3, DARK);
        self.line(x - 1, base - 1, x - 1, base - 7, WOOD);
        for tier in (0..5).rev() {
            let start = root + tier * h / 7;
            let reach = 3 + h / 7 + tier / 2;
            for dx in -width..=width {
                let tip = grain(salt, dx, tier);
                let len = (width * (tier + 2) / 6).max(2);
                if dx.abs() > len || (tip < 38 && dx.abs() == len) {
                    continue;
                }
                let top = start + dx.abs() * reach / (len + 1);
                let last = (start + reach + tip % 3 - 1).min(base - 3);
                for y in top..=last {
                    let lit = dx < 0 && y <= top + 1;
                    let color = if frost && y <= top + 1 && tip > 24 {
                        if dx < 0 {
                            0xfff0ce
                        } else {
                            0x9ecbd1
                        }
                    } else {
                        PINE[if y == last {
                            0
                        } else if lit {
                            4 + (tip % 5 == 0) as usize
                        } else if y == top {
                            3
                        } else if dx > 0 {
                            1
                        } else {
                            2
                        }]
                    };
                    self.mark(x + dx, y, color);
                }
            }
        }
    }
}

impl Pen {
    pub(super) fn mountain(&mut self, k: F, seed: u32) {
        // Back ridges catch the same north-west sun as the canopy. The
        // foreground buttress occludes their feet instead of stacking cones.
        let spurs: &[(i32, i32, i32, i32)] = match k {
            F::Scree => &[(19, 13, 24, 10), (9, 9, 26, 7), (24, 6, 27, 5)],
            F::Crag => &[(8, 7, 23, 13), (19, 11, 25, 22), (13, 9, 27, 10)],
            F::Glacier => &[(21, 10, 23, 18), (12, 12, 25, 23), (21, 9, 27, 9)],
            _ => &[(10, 9, 24, 15), (17, 13, 26, 24), (24, 7, 26, 12)],
        };
        for &(x, w, b, h) in spurs {
            let salt = seed ^ (x as u32 * 37);
            let bend = grain(salt, w, b) % 7 - 3;
            let cap = match k {
                F::Glacier => h * 2 / 3,
                F::Summit => h / 3,
                _ => 0,
            };
            let anchor = x + grain(salt, b, h) % 3 - 1;
            for j in 0..=h {
                let y = b - h + j;
                let shelf = grain(salt, j / 3, 3) % 3;
                let reach = (w * j + h / 2) / h;
                let left = anchor - reach - shelf * j / h;
                let right = anchor + reach + (shelf - 1) * j / h;
                let spine = anchor + (j * bend / h) + (grain(salt, j / 4, 7) % 3 - 1) * j / h;
                for i in left..=right {
                    let n = grain(salt, i, y);
                    let toe = (i - x).abs() * 3 / w + (grain(salt, i / 3, 19) % 3) - 1;
                    if j > h - toe || (j == h - toe && n < 30) {
                        continue;
                    }
                    let fall = if i <= spine { spine - i } else { i - spine };
                    let fold = (fall * 4 + j).rem_euclid(11);
                    let snow = cap > 0
                        && j < cap + grain(salt, i / 2, 23) % 4 - 1 + if fold < 3 { 3 } else { 0 };
                    let rock = match (snow, i <= spine) {
                        (true, true) => {
                            if fold > 7 {
                                0xdce5da
                            } else {
                                0xfff4d6
                            }
                        }
                        (true, false) => {
                            if fold < 4 {
                                0xa5c5da
                            } else {
                                0x6990ac
                            }
                        }
                        (false, true) => match fold {
                            0..=1 => 0xe5c28f,
                            2..=5 => 0xb1967d,
                            6..=8 => 0x8b7a72,
                            _ => 0x665f68,
                        },
                        (false, false) => match fold {
                            0..=3 => 0x334059,
                            4..=8 => 0x47576b,
                            _ => 0x627482,
                        },
                    };
                    let pigment = if j >= h - toe - 1 {
                        0x364356
                    } else if i == left && n > 45 {
                        if snow {
                            0xfff7da
                        } else {
                            0xe4c28d
                        }
                    } else if i == right && j > 4 {
                        0x34415a
                    } else if !snow && j * 3 > h * 2 && n < 33 {
                        0x4b5660
                    } else {
                        rock
                    };
                    self.mark(i, y, pigment);
                }
            }
        }
        for i in 0..13 {
            let x = grain(seed, i, 81) % 26 + 3;
            let y = grain(seed, i, 82) % 4 + 24;
            self.mark(x, y, 0x374657);
            self.mark(x, y - 1, if i % 3 == 0 { 0xb4997f } else { 0x7f807c });
        }
    }

    pub(super) fn grasses(&mut self, seed: u32) {
        // Three tufts at different depths. The same warm tips double
        // as a seed head when the meadow applies its green tint.
        for (x, y) in [(9, 24), (23, 25), (15, 27)] {
            for dx in -3i32..=3 {
                let h = 6 + grain(seed, x + dx, y) % 9 - dx.abs();
                let tip = x + 2 * dx;
                self.line(x + dx, y, tip, y - h, 0x695034);
                self.line(
                    x + dx,
                    y - 1,
                    tip,
                    y - h,
                    if dx < 0 { 0xd49d43 } else { 0xa27635 },
                );
                if h >= 8 {
                    self.line(tip, y - h + 2, tip - 1, y - h - 1, 0xfbc95c);
                    self.dot(tip - 1, y - h - 1, 0xffefb1);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn landscape_silhouettes_are_stable_seeded_and_clear_of_the_gutter() {
        let mut profiles = std::collections::BTreeSet::new();
        for k in [
            F::OldOak,
            F::Crown,
            F::RedMaple,
            F::CopperBeech,
            F::Cherry,
            F::Cedar,
            F::Osier,
            F::Cypress,
            F::Timberline,
            F::FirGroup,
            F::Mangrove,
            F::Glacier,
            F::Summit,
            F::Crag,
            F::Scree,
            F::DuneGrass,
        ] {
            let img = paint_seeded(k, 9181);
            assert_eq!(img, paint_seeded(k, 9181));
            assert_ne!(img, paint_seeded(k, 1 << 48 | 9181), "{k:?}");
            let mask = img.data.chunks_exact(4).map(|p| p[3]).collect::<Vec<_>>();
            assert!(profiles.insert(mask), "{k:?}");
            for seed in [0, 1, 9181, 13762283057876645407, u64::MAX] {
                let img = paint_seeded(k, seed);
                for x in 0..32 {
                    for (u, v) in [(x, 0), (x, 31), (0, x), (31, x)] {
                        assert_eq!(img.get(u, v)[3], 0, "{k:?} seed {seed}");
                    }
                }
            }
        }
    }
}
