// SPDX-License-Identifier: Apache-2.0
//! One atlas cell per real stage. Ground cover, shadows, posts, vines and
//! fruit all share the original field's single draw call.
use super::*;
use crate::civilizations::CivicCrop;

impl Pen {
    pub(super) fn rotation(&mut self, crop: CivicCrop, stage: i32) {
        let soil = match crop {
            CivicCrop::Barley => [0x5e3734, 0xa6633c, 0xd88c4d],
            CivicCrop::Sunflower => [0x5f3a32, 0x9e6037, 0xdb9b5d],
            CivicCrop::Squash => [0x4f342f, 0x794537, 0xb27146],
            CivicCrop::Pea => [0x43303c, 0x764437, 0xb47558],
        };
        self.rect(3, 6, 28, 29, soil[0]);
        self.rect(2, 7, 29, 27, soil[1]);
        self.line(3, 6, 28, 6, soil[2]);
        // Staggered clods break up straight ridges at the edge.
        for y in 7..28 {
            for x in 2..30 {
                let v = (x * 31 + y * 23 + x * y * 5) % 29;
                if v == 0 || v == 1 {
                    self.dot(x, y, soil[v as usize * 2]);
                }
            }
        }
        for row in 0..3 {
            let y = 11 + row * 7;
            self.line(2, y + 1, 29, y + 1, soil[0]);
            self.line(3, y + 2, 28, y + 2, soil[2]);
            match crop {
                CivicCrop::Barley => {
                    let straw = [0x427040, 0x538335, 0x82a63a, 0xb5902c, 0xc07b21][stage as usize];
                    let tips = [0xb0dc56, 0xb9ea70, 0xd8ea78, 0xffdd64, 0xffc643][stage as usize];
                    for col in 0..8 {
                        let x = 4 + 3 * col + row % 2;
                        let h = 2 + stage + col % 2;
                        self.line(x + 1, y, x + 2, y - 2, soil[0]);
                        self.line(x, y, x - 1, y - h, straw);
                        self.line(x, y - 1, x + 1, y - h + 1, tips);
                        self.dot(x - 1, y - h, tips);
                        if stage >= 3 {
                            self.line(x - 1, y - h, x, y - h - 2, tips);
                            self.dot(x - 1, y - h - 1, LIGHT);
                        }
                    }
                }
                CivicCrop::Sunflower => {
                    for col in 0..3 {
                        let x = 6 + 8 * col + (row + col) % 2 * 2;
                        let b = y - 2 - stage;
                        self.oval(x + 1, y, 3, 1, soil[0]);
                        self.line(x, y, x, b, 0x213e3b);
                        self.dot(x, b, 0xd0ed61);
                        for (a, j) in [(-2, 1), (1, 0)] {
                            self.oval(x + a, y - 1 - j, 1, 1, 0x32723e);
                            self.line(x + a, y - 2 - j, x + a + 1, y - 1 - j, 0x99ce46);
                        }
                        if stage >= 2 {
                            let r = stage - 1;
                            self.oval(x + 1, b + 1, r, r, 0x6e3d2b);
                            self.oval(x, b, r, r, if stage == 2 { 0x91b937 } else { 0xf59516 });
                            if stage >= 3 {
                                for (a, j) in [
                                    (-r, 0),
                                    (r, 0),
                                    (0, r),
                                    (0, -r),
                                    (-2, -2),
                                    (2, -2),
                                    (-2, 2),
                                    (2, 2),
                                ] {
                                    self.dot(x + a, b + j, 0xffea41);
                                }
                                self.oval(x, b, r - 1, r - 1, 0x843d1a);
                                self.dot(x - 1, b - 1, 0xffffff);
                                self.dot(x, b, 0x4c2830);
                            }
                        }
                    }
                }
                CivicCrop::Squash => {
                    for col in 0..3 {
                        let x = 6 + 8 * col + row % 2 * 2;
                        self.oval(x + 1, y, 3, 1, soil[0]);
                        for (a, j) in [(-2, -2), (1, -3), (2, -1)] {
                            let r = 1 + stage.min(2);
                            self.oval(x + a, y + j, r, r - 1, 0x1e4f39);
                            self.oval(x + a - 1, y + j - 1, r - 1, r - 1, 0x438638);
                            self.dot(x + a - 1, y + j - 2, 0x9fcd53);
                        }
                        if stage >= 2 {
                            let r = stage - 1;
                            self.oval(x, y - 1, r, r - 1, 0x852e21);
                            self.oval(x, y - 2, r, r - 1, 0xf27323);
                            self.line(x - 1, y - r, x - 1, y - 2, 0xffb632);
                            self.dot(x, y - r - 1, 0x85ac35);
                            if stage == 4 {
                                self.line(x + 1, y - 3, x + 1, y, 0xc54f16);
                                self.dot(x - 2, y - 3, 0xffdf73);
                            }
                        }
                    }
                }
                CivicCrop::Pea => {
                    // Bean poles and string stand before the vines climb.
                    for x in [4, 15, 26] {
                        self.post(x, y - 7, y);
                    }
                    self.line(4, y - 6, 27, y - 6, CREAM);
                    for col in 0..5 {
                        let x = 5 + 5 * col;
                        for n in 0..=stage + 1 {
                            let a = x + (n + col + row) % 2 * 2 - 1;
                            self.oval(a, y - n, 2, 1, 0x195d48);
                            self.line(a - 1, y - n - 1, a, y - n - 1, 0x72bb4e);
                        }
                        if stage >= 2 {
                            let bud = y - stage - (col % 2);
                            self.dot(x, bud, 0xde86ff);
                            self.dot(x + 1, bud - 1, 0xffdaff);
                            if stage == 4 {
                                self.line(x, y - 2, x + 1, y, 0xadda36);
                                self.dot(x, y - 1, 0xe0ed61);
                            }
                        }
                    }
                }
            }
        }
        for (a, b) in [(3, 10), (20, 27)] {
            self.post(a, 25, 29);
            self.post(b, 25, 29);
            self.line(a, 27, b, 27, DARK);
            self.line(a, 26, b, 26, HONEY);
            self.dot(a, 25, CREAM);
        }
    }
}
