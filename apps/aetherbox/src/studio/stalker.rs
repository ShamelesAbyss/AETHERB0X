// SPDX-License-Identifier: Apache-2.0
//! Moonlit chitin on the six existing Gloom Stalker frames. Both ages share
//! these frames. The live renderer still scales each animal by its true stage.
use super::{detailed_organism, organism, ImageRgba, StudioFrame, INNER};

const INK: [u8; 3] = [19, 20, 43];
const FROST: [u8; 3] = [197, 242, 248];

// ETHELIA's eight-legged rig shifts the head forward by one texel in the
// reaching pose. Place the eyes and abdominal markings in that moving frame.
pub(super) fn bake(key: StudioFrame, seed: u64) -> ImageRgba {
    use StudioFrame::*;
    let (mut sprite, eye_x, eye_y) = match key {
        GloomStalker => (organism(key, seed), 22, 17),
        GloomScuttle => (organism(key, seed), 23, 17),
        GloomBramble => (detailed_organism(key, seed), 20, 19),
        GloomBrambleMove => (detailed_organism(key, seed), 21, 19),
        GloomRazor => (detailed_organism(key, seed), 22, 17),
        GloomRazorMove => (detailed_organism(key, seed), 23, 17),
        _ => unreachable!("only Gloom Stalker poses"),
    };
    let bramble = matches!(key, GloomBramble | GloomBrambleMove);
    let razor = matches!(key, GloomRazor | GloomRazorMove);
    let eyes = if bramble {
        [86, 255, 214]
    } else {
        [255, 175, 54]
    };
    let mix = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let (shell, sheen, rim) = match mix >> 62 {
        0 => ([54, 45, 92], [116, 98, 174], [171, 179, 240]),
        1 => ([43, 56, 95], [76, 127, 173], [149, 205, 230]),
        2 => ([65, 40, 82], [140, 90, 156], [205, 167, 231]),
        _ => ([34, 57, 77], [69, 127, 144], [142, 208, 206]),
    };
    for y in 1..INNER - 1 {
        for x in 1..INNER - 1 {
            let [_, light, _, alpha] = sprite.get(x, y);
            if alpha == 0 {
                continue;
            }
            let clear = |u, v| sprite.get(u, v)[3] == 0;
            let edge = clear(x - 1, y) || clear(x + 1, y) || clear(x, y - 1) || clear(x, y + 1);
            let u = x as i32 - eye_x;
            let v = y as i32 - eye_y;
            let pigment = match (u, v) {
                // Principal eye with a smaller lateral eye behind it.
                (0, 0) => [255, 255, 213],
                (-2 | 1, 0) | (0, 1) => eyes,
                _ if edge => INK,
                (-3..=2, -1..=1) => INK,
                (0 | 2, 2) => FROST,
                // Bramble carries a swept crest and a crescent on its shell.
                (_, ..=-7) if bramble => FROST,
                (-6..=-3, ..=-4) if bramble => rim,
                (-12..=-8, -4..=0) if bramble && u + 12 == (v + 2).abs() => FROST,
                // Two broken, rearward slashes on the longer Razor abdomen.
                (-16..=-8, -4..=-1) if razor && matches!(u - v, -11 | -7) => rim,
                // Separate the upper leg joints from the darker far legs.
                (_, 2..) if light >= 120 => rim,
                (_, 2..) if light >= 59 => sheen,
                (_, 2..) if light >= 33 => shell,
                (_, 2..) => INK,
                _ if clear(x, y.saturating_sub(2)) => rim,
                _ if v <= -3 || light >= 143 => sheen,
                _ => shell,
            };
            sprite.set(x, y, [pigment[0], pigment[1], pigment[2], alpha]);
        }
    }
    sprite
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::{StudioAtlas, StudioFrame::*};

    #[test]
    fn hunter_poses_keep_all_six_registered_silhouettes_and_their_eyes() {
        assert_eq!(StudioFrame::ALL.len(), 224);
        let poses = [
            (GloomStalker, 30, 22, 17),
            (GloomScuttle, 31, 23, 17),
            (GloomBramble, 60, 20, 19),
            (GloomBrambleMove, 61, 21, 19),
            (GloomRazor, 62, 22, 17),
            (GloomRazorMove, 63, 23, 17),
        ];
        for seed in [0, 9181, 13762283057876645407, u64::MAX] {
            for (key, id, x, y) in poses {
                assert_eq!(key as usize, id);
                assert_eq!(
                    StudioAtlas::frame_rect(key),
                    [2 + id % 6 * 36, 2 + id / 6 * 36, 32, 32]
                );
                let original = if id < 32 {
                    organism(key, seed)
                } else {
                    detailed_organism(key, seed)
                };
                let sprite = bake(key, seed);
                assert!(sprite
                    .data
                    .chunks_exact(4)
                    .zip(original.data.chunks_exact(4))
                    .all(|(a, b)| a[3] == b[3] && (b[3] != 0 || a == b)));
                assert_eq!(sprite.get(x, y), [255, 255, 213, 255], "{key:?} {seed}");
                let accent = if matches!(key, GloomBramble | GloomBrambleMove) {
                    [86, 255, 214, 255]
                } else {
                    [255, 175, 54, 255]
                };
                assert_eq!(sprite.get(x - 2, y), accent, "{key:?} {seed}");
            }
        }
    }
}
