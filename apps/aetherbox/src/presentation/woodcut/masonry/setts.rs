// SPDX-License-Identifier: Apache-2.0
//! Worn setts for the fifteen existing traffic masks. All texture work is
//! done during the atlas bake. The live road tint still supplies the local
//! stone, wetness and traffic wear.
use eidolith::worldforge::cosmogenesis::descriptor::hash_domain;

#[derive(Clone, Copy)]
struct Stone {
    x: i32,
    y: i32,
    grain: u32,
}

pub(super) struct Setts {
    stones: [[Stone; 6]; 8],
}

impl Setts {
    pub(super) fn new(seed: u64, mask: usize) -> Self {
        // Place one center per lattice cell. Vary both axes in half-texels
        // and stagger the courses so long seams break between stones.
        let stones = std::array::from_fn(|row| {
            std::array::from_fn(|col| {
                let x = col as i32;
                let y = row as i32;
                // All possible exits share one pattern on the perimeter. Inside
                // the junction, let the actual traffic arms change the stonework.
                let mix = if (1..=4).contains(&x) && (2..=5).contains(&y) {
                    mask as u32
                } else {
                    0
                };
                let n = hash_domain(seed, 0x53455454, 0, x, y, mix) as u32;
                Stone {
                    x: (x * 64 + 16 * (y & 1)) / 6 + (n % 5) as i32 + 2,
                    y: y * 8 + ((n >> 4) % 5) as i32 + 2,
                    grain: n >> 8,
                }
            })
        });
        Self { stones }
    }

    pub(super) fn color(&self, x: i32, y: i32, grit: i32) -> u32 {
        // The nearest two centers define a chipped joint. A small value
        // change within the larger faces keeps distant streets readable.
        let (mut first, mut second) = (i32::MAX, i32::MAX);
        let (mut light, mut grain) = (0, 0);
        let i = x * 6 / 32;
        let j = y / 4;
        for v in j - 1..=j + 1 {
            for u in i - 1..=i + 1 {
                let stone = self.stones[v.rem_euclid(8) as usize][u.rem_euclid(6) as usize];
                let dx = 2 * x + 1 - stone.x - 64 * u.div_euclid(6);
                let dy = 2 * y + 1 - stone.y - 64 * v.div_euclid(8);
                let d = dx * dx + dy * dy;
                if d < first {
                    second = first;
                    first = d;
                    light = dx + dy * 2;
                    grain = stone.grain;
                } else {
                    second = second.min(d);
                }
            }
        }
        let joint = second - first;
        if joint <= 6 + grit / 6 {
            return if grit < 6 { 0x896b55 } else { 0xa08468 };
        }
        if joint <= 30 && light < -3 {
            return if grain & 1 == 0 { 0xffe6ae } else { 0xefce9d };
        }
        if light >= 7 || (joint < 24 && light > 0) {
            return if grain & 2 == 0 { 0xb6906a } else { 0xc09c7d };
        }
        [
            0xdfb982, 0xe9c594, 0xd4ad81, 0xe2bb92, 0xcda67e, 0xd6b48d, 0xe5c290, 0xd9b281,
        ][grain as usize & 7]
    }
}

#[cfg(test)]
mod tests {
    use crate::presentation::woodcut::paint_seeded;
    use crate::studio::StudioFrame as F;

    #[test]
    fn all_junctions_vary_by_world_without_moving_their_footprints() {
        let mut interiors = std::collections::BTreeSet::new();
        for mask in 1..=15 {
            let key = F::ALL[F::Lane1 as usize + mask - 1];
            let a = paint_seeded(key, 9181);
            assert_eq!(a, paint_seeded(key, 9181));
            let b = paint_seeded(key, 9181 | (1 << 58));
            let mut varied = 0;
            let mut center = Vec::new();
            for y in 0..32 {
                for x in 0..32 {
                    let first = a.get(x, y);
                    let second = b.get(x, y);
                    assert_eq!(first[3], second[3]);
                    varied += usize::from(first != second);
                    if (11..21).contains(&x) && (11..21).contains(&y) {
                        center.push(first);
                    }
                }
            }
            assert!(varied > 70);
            assert!(interiors.insert(center));
        }
    }

    #[test]
    fn adding_traffic_to_a_crossroad_preserves_each_open_approach() {
        for seed in [0, 9181, u64::MAX] {
            let four = paint_seeded(F::Lane15, seed);
            for mask in 1..=14 {
                let road = paint_seeded(F::ALL[F::Lane1 as usize + mask - 1], seed);
                for p in 0..32 {
                    for (x, y, bit) in [(p, 0, 1), (31, p, 2), (p, 31, 4), (0, p, 8)] {
                        if mask & bit != 0 {
                            assert_eq!(road.get(x, y), four.get(x, y), "mask {mask} at {x},{y}");
                        }
                    }
                }
            }
        }
    }
}
