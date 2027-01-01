// SPDX-License-Identifier: Apache-2.0
//! Woodland coats for ETHELIA's eight Verdant Stag poses.
use super::{ImageRgba, INNER};

type Rgb = [u8; 3];
const INK: Rgb = [43, 28, 41];
const CREAM: Rgb = [255, 241, 186];
const PALE: Rgb = [240, 197, 140];
const CHESTNUT: Rgb = [99, 52, 52];

// The muzzle and shoulder move independently. Keep the eye with the face
// and the fawn's pattern with the ribcage, including during a long stride.
fn landmarks(sprite: &ImageRgba) -> Option<(usize, usize)> {
    let right = |rows: std::ops::RangeInclusive<usize>| {
        (1..INNER - 1)
            .rev()
            .find(|&x| rows.clone().any(|y| sprite.get(x, y)[3] != 0))
    };
    Some((right(12..=14)?, right(17..=17)?))
}

// Color only the occupied texels at atlas bake time. The pose lighting
// separates the far legs from the near pair and picks out antler branches.
pub(super) fn coat(sprite: &mut ImageRgba, seed: u64, young: bool) {
    let Some((nose, chest)) = landmarks(sprite) else {
        return;
    };
    let key = (seed ^ seed.rotate_left(17)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let (sun, fur, shadow) = match key >> 62 {
        0 => ([251, 183, 101], [212, 118, 62], [152, 70, 49]),
        1 => ([242, 157, 92], [191, 91, 57], [129, 59, 53]),
        2 => ([224, 169, 123], [173, 106, 77], [115, 67, 59]),
        _ => ([250, 188, 117], [198, 132, 69], [138, 77, 45]),
    };
    let fleck = (key >> 32) as usize & 1;
    for y in 1..INNER - 1 {
        for x in 1..INNER - 1 {
            let [_, light, _, alpha] = sprite.get(x, y);
            if alpha == 0 {
                continue;
            }
            let clear = |u, v| sprite.get(u, v)[3] == 0;
            let edge = clear(x, y - 1) || clear(x, y + 1) || clear(x - 1, y) || clear(x + 1, y);
            let face = nose.saturating_sub(x);
            let flank = chest.saturating_sub(x);
            let pigment = match y {
                _ if edge => INK,
                // Rose-lined ears on the young, pale tines on adults.
                ..=10 if young && light >= 115 => [245, 153, 119],
                ..=10 if young => shadow,
                ..=11 if light < 72 => CHESTNUT,
                ..=11 if light < 140 => PALE,
                ..=11 => CREAM,
                12..=15 => match (face, y) {
                    (4, 13) | (0..=1, 14) => INK,
                    (4, 12) | (2..=4, 14) => CREAM,
                    (3, 13) | (4..=5, 15) => PALE,
                    (7.., _) => shadow,
                    (_, 12) => sun,
                    _ => fur,
                },
                // White throat, tail flash and two offset rows of fawn spots.
                _ if flank == 1 && y <= 20 => CREAM,
                ..=19 if flank == 2 => PALE,
                ..=18 if flank >= 11 => CREAM,
                17 | 19 if young && (4..=10).contains(&flank) && (flank + y + fleck) % 3 == 0 => {
                    CREAM
                }
                16 => sun,
                17..=18 if young || light >= 112 => sun,
                17..=18 => fur,
                19 if young || (4..=6).contains(&flank) => fur,
                19 => shadow,
                20 if (5..=7).contains(&flank) => PALE,
                20..=22 if light >= 87 => shadow,
                23..=25 if light >= 72 => fur,
                20..=25 if light >= 41 => CHESTNUT,
                26 if light >= 100 => PALE,
                _ => INK,
            };
            sprite.set(x, y, [pigment[0], pigment[1], pigment[2], alpha]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{living_organism, StudioFrame::*};

    #[test]
    fn same_pose_has_stable_coat_variants_without_recutting_its_outline() {
        let mut original = living_organism(StagYoungWalkA, 9181);
        let alpha: Vec<_> = original.data.iter().skip(3).step_by(4).copied().collect();
        let mut coats = std::collections::BTreeSet::new();
        for seed in 0..12 {
            let mut sample = original.clone();
            coat(&mut sample, seed, true);
            assert!(sample
                .data
                .iter()
                .skip(3)
                .step_by(4)
                .copied()
                .eq(alpha.iter().copied()));
            coats.insert(sample.data);
        }
        assert!(coats.len() >= 4);
        coat(&mut original, 0, true);
        assert!(coats.contains(&original.data));
    }

    #[test]
    fn muzzle_and_spots_travel_with_the_pose() {
        let poses = [
            StagIdleA,
            StagIdleB,
            StagWalkA,
            StagWalkB,
            StagYoungIdleA,
            StagYoungIdleB,
            StagYoungWalkA,
            StagYoungWalkB,
        ];
        for seed in [0, 9181, 13762283057876645407, u64::MAX] {
            for (i, pose) in poses.into_iter().enumerate() {
                assert_eq!(pose as usize, 64 + i);
                let sprite = living_organism(pose, seed);
                let (nose, chest) = landmarks(&sprite).unwrap();
                assert_eq!(sprite.get(nose - 4, 13)[..3], INK, "{pose:?} {seed}");
                let spots = (4..=10)
                    .filter(|&u| sprite.get(chest - u, 19)[..3] == CREAM)
                    .count();
                assert_eq!(spots >= 2, i >= 4, "{pose:?} {seed}");
            }
        }
    }
}
