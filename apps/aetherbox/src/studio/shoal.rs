// SPDX-License-Identifier: Apache-2.0
//! Pearl scales and sunlit fins for the eight live Abyss Shoal poses.
use super::{ImageRgba, INNER};

const INK: [u8; 3] = [17, 28, 57];
const PEARL: [u8; 3] = [244, 255, 231];
const GOLD: [u8; 3] = [255, 214, 109];

// Pigment follows the posed ETHELIA silhouette. The snout shifts several pixels
// in a turn, so anchor the eye and scales to it, never to the edge of the cell.
// Only the atlas baker pays for this pass. The live vigor and effect tints still
// apply at draw time.
pub(super) fn illuminate(sprite: &mut ImageRgba, seed: u64, young: bool) {
    let Some(nose) = (1..INNER - 1)
        .rev()
        .find(|&x| (1..INNER - 1).any(|y| sprite.get(x, y)[3] != 0))
    else {
        return;
    };
    let (fin, shade) = match (seed ^ seed.rotate_left(23)) % 3 {
        0 => ([255, 144, 72], [184, 72, 67]),
        1 => ([255, 124, 106], [177, 63, 88]),
        _ => ([255, 164, 74], [190, 85, 58]),
    };
    let eye = if young { 14 } else { 16 };
    for y in 1..INNER - 1 {
        for x in 1..=nose {
            let [_, light, _, alpha] = sprite.get(x, y);
            if alpha == 0 {
                continue;
            }
            let clear = |u, v| sprite.get(u, v)[3] == 0;
            let edge = clear(x, y - 1) || clear(x, y + 1) || clear(x - 1, y) || clear(x + 1, y);
            let back = nose - x;
            let pigment = match (back, y) {
                // A black pupil under the gold brow. Fry carry it higher.
                (2, h) if h == eye => INK,
                (2, h) if h + 1 == eye => PEARL,
                _ if edge => INK,
                (1..=3, h) if h <= eye => GOLD,
                // Forked tail, dorsal sail and the lower fin fold with the rig.
                (15.., _) | (7..=14, ..=13 | 19..) => {
                    if back >= 19 || y <= 10 {
                        GOLD
                    } else if light >= 154 {
                        fin
                    } else {
                        shade
                    }
                }
                // Gill cover, luminous lateral line and silver countershading.
                (5, 15..=17) => GOLD,
                (7 | 10 | 13, 16) => PEARL,
                (_, 18..) => [131, 207, 220],
                (_, 17) => PEARL,
                (_, 16) => [43, 76, 137],
                _ if light > 200 => [91, 243, 228],
                _ => [40, 157, 186],
            };
            sprite.set(x, y, [pigment[0], pigment[1], pigment[2], alpha]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{living_organism, StudioFrame};

    #[test]
    fn live_poses_keep_their_eyes_and_flank_lights_through_a_turn() {
        use StudioFrame::*;
        let poses = [
            ShoalIdleA,
            ShoalIdleB,
            ShoalSwimA,
            ShoalSwimB,
            ShoalYoungIdleA,
            ShoalYoungIdleB,
            ShoalYoungSwimA,
            ShoalYoungSwimB,
        ];
        for seed in [0, 9181, u64::MAX] {
            for (i, pose) in poses.into_iter().enumerate() {
                assert_eq!(pose as usize, 72 + i);
                let sprite = living_organism(pose, seed);
                let nose = (0..INNER)
                    .rev()
                    .find(|&x| (0..INNER).any(|y| sprite.get(x, y)[3] != 0))
                    .unwrap();
                let eye = if i >= 4 { 14 } else { 16 };
                assert_eq!(sprite.get(nose - 2, eye)[..3], INK, "{pose:?} {seed}");
                assert_eq!(sprite.get(nose - 2, eye - 1)[..3], PEARL, "{pose:?} {seed}");
                assert_eq!(sprite.get(nose - 10, 16)[..3], PEARL, "{pose:?} {seed}");
            }
        }
    }
}
