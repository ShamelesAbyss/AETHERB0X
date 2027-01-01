// SPDX-License-Identifier: Apache-2.0
//! Two 32-square cells, eight cutouts. Each quadrant has its own clear edge.
//! Wing roots are at the left. One half can be reflected about the thorax.
use super::{Pen, CREAM, HONEY, INK, LIGHT};

impl Pen {
    pub(super) fn clusters(&mut self, seed: u32) {
        let bud = |x: i32| ((seed.rotate_left(x as u32) >> 28) % 3) as i32 - 1;
        for (x, y) in [(0, 0), (16, 0), (0, 16), (16, 16)] {
            self.oval(x + 8, y + 12, 6, 1, 0x174434);
            for i in [3, 7, 10, 12] {
                let s = if i % 2 == 0 { 1 } else { -1 };
                self.line(x + i, y + 12, x + i + s * 2, y + 10, 0x336d35);
                self.line(x + i, y + 11, x + i + s * 2, y + 9, 0x96be4b);
            }
        }
        // Ragged pink poppies with separate back petals and pollen.
        for (x, y) in [(4, 6), (9, 4), (12, 8), (6, 9)] {
            let y = y + bud(x);
            self.line(x, y + 1, x - 1, 12, 0x21613d);
            self.oval(x, y, 2, 2, 0x6d2947);
            self.rect(x - 1, y - 2, x + 1, y + 1, 0xd94758);
            self.dot(x, y - 2, 0x983843);
            self.dot(x + 1, y + 1, 0xf97867);
            self.line(x - 2, y - 1, x - 1, y - 2, 0xffb584);
            self.dot(x + 2, y - 1, 0xff9675);
            self.dot(x, y, 0x572841);
            self.dot(x - 1, y, HONEY);
        }
        // Staggered bells, climbing opposite sides of three stems.
        for (x, y) in [(20, 5), (24, 2), (28, 4)] {
            let y = (y + bud(x)).max(2);
            self.line(x, 12, x, y, 0x20543b);
            for i in 0..4 {
                let s = if i % 2 == 0 { -1 } else { 1 };
                let h = y + 2 * i;
                self.line(x, h, x + s, h + 1, 0x563587);
                self.line(
                    x,
                    h - 1,
                    x + s,
                    h,
                    [0xf5cfed, 0xdf9fdd, 0xb078ce, 0x8b86d9][i as usize],
                );
                self.dot(x + s, h - 1, 0xe5bdfc);
            }
        }
        // Sun-eyed marguerites.
        for (x, y) in [(4, 22), (8, 20), (12, 23), (7, 25)] {
            let y = y + bud(x + 16);
            self.line(x, 28, x, y, 0x285830);
            self.oval(x, y + 1, 2, 1, 0xb26725);
            let c = if x % 3 == 1 { 0xffc334 } else { LIGHT };
            self.rect(x - 2, y - 1, x + 2, y, c);
            self.rect(x - 1, y - 2, x + 1, y + 1, c);
            self.dot(x, y, 0xfd812b);
            self.dot(x - 1, y, 0xffde45);
        }
        // Broad caps, luminous gills, reflected light on paired stalks.
        for (x, y, w) in [(22, 21, 4), (27, 24, 3), (20, 26, 2)] {
            self.rect(x - 1, y, x + 1, 28, 0x183e57);
            self.line(x, y, x, 27, 0x78edda);
            self.oval(x, y, w, 2, 0x143459);
            self.line(x - w + 1, y + 1, x + w - 1, y + 1, 0x74fff5);
            self.oval(x, y - 1, w - 1, 2, 0x0ca8bb);
            self.line(x - w + 2, y - 2, x + 1, y - 3, 0x8bfff4);
            self.dot(x - 1, y - 1, LIGHT);
            self.dot(x + 1, y, 0x62f6db);
        }
    }

    pub(super) fn wings(&mut self) {
        // Two different outlines. The swallowtail has a taper and eye-spots.
        for (x, shape, a, b, c) in [
            (
                0,
                [0, 0, 12, 10, 8, 6, 4, 2, 1, 1, 2, 2, 3, 4, 0],
                0xfb732f,
                0xffce48,
                0xe54132,
            ),
            (
                16,
                [0, 12, 10, 8, 5, 4, 3, 2, 1, 2, 2, 3, 4, 7, 9],
                0x1377d0,
                0x69fff1,
                0x594dcb,
            ),
        ] {
            let edges = if x == 0 {
                [0, 0, 13, 14, 14, 13, 12, 10, 8, 9, 10, 10, 9, 7, 0]
            } else {
                [0, 13, 14, 14, 13, 12, 11, 9, 7, 9, 10, 10, 9, 9, 10]
            };
            for y in 1..15 {
                if shape[y] == 0 {
                    continue;
                }
                for i in shape[y]..=edges[y] {
                    let col = if i == shape[y] || i + 1 >= edges[y] {
                        INK
                    } else if y > 8 {
                        c
                    } else if (y as i32) * 2 + i < 21 {
                        b
                    } else {
                        a
                    };
                    self.dot(x + i, y as i32, col);
                }
            }
            self.line(x + 3, 8, x + 10, 5, INK);
            self.line(x + 3, 9, x + 8, 9, INK);
            self.dot(x + 11, 5, CREAM);
            self.dot(x + 12, 4, LIGHT);
            self.dot(x + 10, 7, CREAM);
            self.dot(x + 6, 11, INK);
            self.dot(x + 7, 11, if x == 0 { LIGHT } else { HONEY });
        }
        // Circular mask, not a black gradient. Several translucent instances
        // feather the edge of a pinpoint even on nearest-neighbour samplers.
        self.oval(8, 24, 6, 6, 0xffffff);
        self.line(23, 22, 20, 18, INK);
        self.line(24, 22, 27, 18, INK);
        self.rect(22, 21, 25, 23, INK);
        self.rect(23, 23, 24, 28, INK);
        self.line(23, 23, 23, 25, HONEY);
        self.dot(22, 21, CREAM);
    }
}
