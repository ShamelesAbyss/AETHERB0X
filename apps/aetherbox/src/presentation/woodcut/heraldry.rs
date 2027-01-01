// SPDX-License-Identifier: Apache-2.0
//! A kite shield, axe and pike in two poses and two heraldic badges use
//! disjoint parts of the Pike cell. The standard has its own marching folds.
use super::{Pen, BEAM, CREAM, DARK, HONEY, INK, LIGHT, SHALE, WOOD};

impl Pen {
    pub(super) fn pike(&mut self) {
        // A cut sun and a winged axe. Use the tapered rays as sparks.
        self.line(1, 1, 6, 7, HONEY);
        self.line(2, 7, 7, 1, 0xff8733);
        self.line(1, 5, 7, 4, HONEY);
        self.oval(4, 4, 2, 2, 0xffbd4a);
        self.line(2, 2, 6, 6, CREAM);
        self.line(3, 6, 6, 2, LIGHT);
        self.rect(3, 3, 4, 4, 0xffffff);
        self.dot(1, 7, LIGHT);
        self.dot(6, 8, WOOD);
        self.line(12, 1, 12, 8, INK);
        for d in [-1, 1] {
            self.line(12, 3, 12 + d * 3, 1, INK);
            self.line(12, 4, 12 + d * 3, 6, INK);
            self.line(12 + d, 4, 12 + d * 3, 2, CREAM);
            self.line(12 + d, 4, 12 + d * 3, 5, LIGHT);
            self.dot(12 + d * 3, 4, CREAM);
        }
        self.dot(12, 8, DARK);
        // A metal rim, faceted kite and central boss. Realm colors are
        // applied to the cloth and shield independently of the spearhead.
        for i in 0..15i32 {
            let y = 10 + i;
            let w = match i {
                0 => 2,
                1 => 5,
                2..=7 => 6,
                _ => 14 - i,
            };
            self.line(8 - w, y, 8 + w, y, INK);
            if w > 1 {
                self.line(9 - w, y, 7 + w, y, 0xefe9de);
                self.dot(7 + w, y, 0xb7a8a4);
            }
            if w > 2 {
                self.line(10 - w, y, 6 + w, y, 0x9899a2);
                self.line(10 - w, y, 8, y, 0xd8dfdb);
            }
        }
        self.line(8, 12, 8, 21, DARK);
        self.line(4, 16, 12, 16, INK);
        self.oval(8, 16, 2, 2, 0xffffff);
        self.dot(8, 16, DARK);
        self.dot(7, 15, LIGHT);
        // Two upright silhouettes in eight texels each. A broad moon axe
        // and a leaf blade with a short streaming knot on the socket.
        for x in [19, 27] {
            self.line(x - 2, 24, x, 5, INK);
            self.line(x - 1, 24, x + 1, 5, BEAM);
            self.line(x, 23, x + 2, 5, HONEY);
            self.line(x, 14, x + 1, 8, CREAM);
            self.line(x - 2, 21, x, 21, DARK);
            self.line(x - 2, 22, x, 22, CREAM);
        }
        for x in [17, 22] {
            let mid = if x == 17 { 18 } else { 21 };
            self.line(x, 2, x, 9, SHALE);
            self.line(x, 2, x, 6, LIGHT);
            self.line(mid, 3, mid, 8, DARK);
            self.line(mid, 3, mid, 5, 0xbbe7eb);
        }
        self.rect(19, 3, 20, 7, INK);
        self.line(19, 4, 20, 4, HONEY);
        self.line(19, 5, 20, 5, CREAM);
        self.line(19, 6, 20, 6, BEAM);
        for i in 0..8 {
            let w = (i.min(8 - i) + 1) / 2;
            self.line(28 - w, i + 1, 28 + w, i + 1, SHALE);
            self.line(28 - w, i + 1, 28, i + 1, 0xbbe7eb);
            self.dot(28, i + 1, LIGHT);
        }
        self.line(25, 9, 30, 9, INK);
        self.line(25, 8, 30, 8, HONEY);
        self.line(28, 10, 30, 12, 0xcb3746);
        self.line(28, 11, 30, 13, 0x981c3c);
        // Side strikes, rotated moon blade and longer tempered point.
        for x in [1, 17] {
            self.rect(x, 28, x + 9, 30, INK);
            self.line(x + 1, 29, x + 9, 29, HONEY);
        }
        self.line(9, 27, 14, 27, LIGHT);
        self.line(10, 28, 13, 28, 0xbbe7eb);
        self.line(11, 29, 12, 29, SHALE);
        self.line(8, 30, 12, 30, DARK);
        self.line(24, 27, 24, 30, HONEY);
        self.line(25, 27, 30, 29, INK);
        self.line(25, 28, 29, 29, 0xbbe7eb);
        self.line(25, 29, 30, 29, LIGHT);
        self.line(25, 30, 28, 30, SHALE);
    }

    pub(super) fn standard(&mut self) {
        // Slim pole to the rear of the commander's shoulder.
        self.line(4, 3, 4, 30, INK);
        self.line(5, 3, 5, 30, 0xfdf6c5);
        self.line(6, 4, 6, 30, SHALE);
        self.oval(5, 3, 2, 2, INK);
        self.line(5, 1, 5, 5, 0xffffff);
        self.line(4, 3, 6, 3, 0xffffff);
        for x in 7..=29 {
            let high = if x < 12 {
                4
            } else if x < 22 {
                5
            } else {
                3
            };
            let taper = (x - 23).max(0);
            let low = 18
                + if x < 12 {
                    0
                } else if x < 22 {
                    1
                } else {
                    -1
                };
            let notch = if x >= 23 { (x - 23) * 2 / 3 } else { 0 };
            let cloth = match x {
                7 | 8 | 18 | 19 => 0xa9abb4,
                9 | 10 | 20 | 21 => 0xcdd2d5,
                24..=26 => 0xd8d9d8,
                _ => 0xffffff,
            };
            self.line(x, high, x, low, INK);
            self.line(x, high + 1, x, low - 1, cloth);
            self.dot(x, high + 1, 0xffffff);
            self.dot(x, low - 2, 0x99969d);
            if taper > 0 {
                for y in 10 - notch..=10 + notch {
                    self.0.set(x as usize, y as usize, [0, 0, 0, 0]);
                }
            }
        }
        self.line(7, 5, 7, 17, 0x5b4456);
        self.line(8, 6, 8, 16, 0xfef0be);
        for x in [11, 22] {
            self.dot(x, 7, 0x6f5e6e);
            self.dot(x, 16, 0x6f5e6e);
        }
    }
}
