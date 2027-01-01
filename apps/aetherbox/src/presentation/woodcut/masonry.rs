// SPDX-License-Identifier: Apache-2.0
//! Cultural rooflines, masonry and heavy-traffic stonework for the shared
//! studio page. All brushwork is baked once, including the scaffold details.
use super::{Pen, BEAM, CREAM, DARK, HONEY, INK, LIGHT, ROOFS, SHALE, STONE, WOOD};
use crate::studio::StudioFrame as F;

mod homes;

const JADE: u32 = 0x319165;
const MOSS: u32 = 0x82c95d;
const PEARL: u32 = 0xf2e4c2;
const CHALK: u32 = 0xccc0a5;
const COPPER: u32 = 0xb75a38;
const MARBLE: u32 = 0x83929c;
const SLATE: u32 = 0x475570;

// Bright plaster, timber shadow, trim, sunward sill.
const WALLS: [[u32; 4]; 5] = [
    [0xffdf9e, 0xcd8050, 0x964936, 0xffefbe],
    [0xc9d4d0, 0x778593, 0x435370, 0xeff3d6],
    [0xe1d187, 0x97704e, 0x60463e, 0xd8f68c],
    [0xe99866, 0x94414a, 0x552f49, 0xffc87e],
    [0xf1dbbe, 0xaa7485, 0x643659, 0xffc8a4],
];

impl Pen {
    fn curb(&mut self, l: i32, r: i32, y: i32) {
        self.rect(l, y, r, y + 3, INK);
        for x in (l + 1..r).step_by(5) {
            let hi = (x + 3).min(r - 1);
            self.line(x, y + 1, hi, y + 1, if x < 18 { CHALK } else { MARBLE });
            self.line(x, y + 2, hi, y + 2, if x < 18 { STONE } else { SHALE });
        }
    }

    fn doorway(&mut self, c: usize, x: i32, y: i32) {
        let [_, _, post, trim] = WALLS[c];
        self.rect(x - 3, y + 1, x + 3, 25, INK);
        self.line(x - 2, y, x + 2, y, post);
        self.line(x - 1, y - 1, x + 1, y - 1, trim);
        self.rect(x - 2, y + 2, x + 2, 25, BEAM);
        self.line(x - 2, y + 2, x - 2, 24, WOOD);
        self.line(x + 1, y + 2, x + 1, 25, DARK);
        self.line(x - 1, y + 1, x + 1, y + 1, HONEY);
        self.dot(x, 23, LIGHT);
        self.line(x - 3, 25, x + 3, 25, CHALK);
        self.line(x - 4, 26, x + 4, 26, STONE);
        self.line(x - 4, 26, x, 26, PEARL);
    }

    fn bastion(&mut self, x: i32, top: i32) {
        self.rect(x - 4, top + 2, x + 4, 25, INK);
        self.rect(x - 3, top + 3, x + 1, 24, CHALK);
        self.rect(x + 2, top + 3, x + 3, 24, MARBLE);
        for y in (top + 5..24).step_by(3) {
            self.line(x - 3, y, x + 1, y, STONE);
            self.dot(x - 1 + y % 3, y - 1, STONE);
            self.dot(x + 2, y, SLATE);
            self.dot(x - 3, y - 1, PEARL);
        }
        for d in [-3, 0, 3] {
            self.rect(x + d - 1, top, x + d + 1, top + 3, SLATE);
            self.rect(x + d - 1, top, x + d, top + 2, CHALK);
            self.line(x + d - 1, top, x + d, top, PEARL);
        }
        self.line(x - 4, top + 3, x + 4, top + 3, PEARL);
        self.line(x - 4, top + 4, x + 4, top + 4, SHALE);
        for y in [top + 6, top + 12] {
            self.rect(x - 2, y, x, y + 3, SLATE);
            self.line(x - 1, y, x - 1, y + 3, INK);
            self.line(x - 1, y + 2, x - 1, y + 3, HONEY);
        }
        self.curb(x - 5, (x + 5).min(30), 23);
    }

    fn citadel(&mut self) {
        self.rect(7, 9, 25, 26, INK);
        self.rect(8, 11, 24, 25, SLATE);
        for i in 0..4 {
            let y = 11 + i * 3;
            for x in (9 + i % 2 * 2..22).step_by(5) {
                self.rect(x, y, x + 3, y + 1, if x < 16 { CHALK } else { STONE });
            }
        }
        for x in [10, 14, 18, 22] {
            self.rect(x, 7, x + 2, 11, MARBLE);
            self.line(x, 7, x + 2, 7, PEARL);
        }
        self.line(10, 11, 23, 11, CHALK);
        self.line(10, 12, 23, 12, SHALE);
        self.oval(16, 20, 6, 6, CHALK);
        self.oval(16, 20, 5, 5, SLATE);
        self.oval(16, 20, 4, 4, INK);
        self.rect(12, 20, 20, 25, INK);
        for x in (13..=19).step_by(2) {
            self.line(x, 17 + (x - 16i32).abs() / 2, x, 24, BEAM);
        }
        self.line(12, 20, 20, 20, WOOD);
        self.line(12, 23, 20, 23, WOOD);
        self.line(14, 16, 18, 16, PEARL);
        self.dot(16, 15, HONEY);
        for x in [10, 22] {
            self.line(x, 18, x, 21, COPPER);
            self.oval(x, 18, 1, 1, HONEY);
            self.dot(x, 17, LIGHT);
        }
        self.bastion(6, 3);
        self.bastion(26, 5);
        self.line(11, 25, 21, 25, CHALK);
        self.line(10, 26, 22, 26, STONE);
        self.line(12, 26, 18, 26, PEARL);
    }

    // Above the foundation, three separately sampled workshop silhouettes
    // share a transparent gutter. Never display these as part of the lot.
    fn shops(&mut self) {
        // Fieldcraft. A steep timber yard with saw teeth and a plank rack.
        self.rect(1, 6, 8, 13, INK);
        self.rect(2, 6, 6, 12, BEAM);
        self.post(2, 7, 12);
        self.post(7, 7, 12);
        self.line(1, 6, 5, 2, DARK);
        self.line(5, 2, 9, 6, DARK);
        self.line(1, 7, 5, 3, HONEY);
        self.line(5, 3, 9, 7, WOOD);
        self.line(2, 9, 7, 9, CREAM);
        self.line(2, 11, 6, 11, WOOD);
        self.line(2, 12, 7, 12, HONEY);
        self.line(4, 5, 4, 8, CHALK);
        self.dot(5, 7, LIGHT);
        // Stonewright. Slate workshop and suspended stone on a brass jib.
        self.rect(11, 8, 19, 13, INK);
        self.rect(12, 9, 15, 12, MARBLE);
        self.line(11, 8, 17, 8, CHALK);
        self.line(12, 10, 14, 10, INK);
        self.dot(14, 11, SHALE);
        self.post(12, 2, 8);
        self.line(12, 6, 15, 3, WOOD);
        self.rect(11, 2, 19, 3, DARK);
        self.line(11, 2, 19, 2, HONEY);
        self.line(17, 3, 17, 7, BEAM);
        self.rect(16, 6, 18, 9, SLATE);
        self.rect(16, 6, 17, 8, CHALK);
        self.line(16, 6, 18, 6, PEARL);
        // Kilnworks. Tall soot flue and open brick arch with a white core.
        self.rect(25, 1, 28, 8, INK);
        self.line(26, 2, 26, 6, COPPER);
        self.line(25, 2, 28, 2, HONEY);
        self.oval(25, 9, 4, 4, DARK);
        self.oval(25, 9, 3, 3, COPPER);
        self.rect(21, 9, 29, 13, INK);
        self.line(21, 8, 29, 8, HONEY);
        self.oval(25, 11, 2, 2, 0xff6d32);
        self.line(25, 9, 25, 12, LIGHT);
        self.line(23, 12, 27, 12, HONEY);
        self.dot(22, 10, COPPER);
        self.dot(28, 10, COPPER);
    }

    pub(super) fn site(&mut self, k: F) {
        if k == F::Citadel {
            self.citadel();
            return;
        }
        self.curb(3, 28, 23);
        self.rect(4, 17, 27, 22, INK);
        self.rect(5, 18, 26, 22, STONE);
        self.rect(7, 19, 24, 22, BEAM);
        for x in (5..26).step_by(5) {
            self.line(x, 17, x + 3, 17, CHALK);
            self.dot(x, 18, SHALE);
        }
        if k == F::Ruin {
            for (x, y) in [(5, 9), (7, 13), (10, 17), (23, 14), (25, 10)] {
                self.rect(x, y, x + 1, 21, SHALE);
                self.dot(x, y, STONE);
            }
            for i in 0..10 {
                self.oval(
                    6 + i * 2,
                    22 - (i * 7 % 5),
                    2,
                    1,
                    if i % 2 == 0 { STONE } else { SHALE },
                );
            }
            self.oval(23, 24, 4, 2, 0x335651);
            self.line(24, 21, 27, 16, MOSS);
            return;
        }
        if k == F::StonePad {
            self.shops();
            // Survey string and four stakes at a reserved lot.
            for x in [5, 25] {
                self.post(x, 15, 19);
                self.post(x - 1, 21, 25);
                self.dot(x, 15, HONEY);
                self.dot(x - 1, 21, HONEY);
            }
            self.line(6, 16, 24, 16, PEARL);
            self.line(5, 22, 23, 22, CREAM);
            self.line(26, 16, 29, 17, COPPER);
            self.line(26, 17, 28, 18, HONEY);
            return;
        }
        for x in [6, 16, 24] {
            self.post(x, 9, 23);
        }
        for y in [10, 16, 22] {
            self.rect(5, y, 26, y + 1, BEAM);
            self.line(5, y, 25, y, WOOD);
            for x in [6, 16, 24] {
                self.dot(x, y, LIGHT);
            }
        }
        for x in [6, 15] {
            self.line(x, 21, x + 8, 11, WOOD);
            self.line(x, 11, x + 8, 21, HONEY);
        }
        for d in [-1, 1] {
            self.line(15, 3, 15 + 11 * d, 10, INK);
            self.line(15, 4, 15 + 11 * d, 11, HONEY);
            self.line(15, 6, 15 + 7 * d, 11, BEAM);
        }
        if k == F::RoofFrame {
            self.rect(7, 13, 23, 22, 0xd7a069);
            self.post(7, 13, 23);
            self.post(20, 13, 23);
            self.rect(14, 17, 18, 23, DARK);
            self.pane(10, 16);
            for x in (5..26).step_by(4) {
                self.line(x, 12, x + 2, 6, WOOD);
            }
        }
        // Deck and rungs stand outside the walls.
        self.post(3, 9, 25);
        self.post(27, 9, 25);
        self.line(2, 15, 29, 15, DARK);
        self.line(2, 14, 29, 14, CREAM);
        self.line(4, 23, 10, 15, HONEY);
        for i in [0, 4] {
            self.line(24 + i, 25, 20 + i, 11, INK);
            self.line(23 + i, 25, 19 + i, 11, HONEY);
        }
        for y in (12..24).step_by(3) {
            let x = 19 + (y - 10) / 4;
            self.line(x, y, x + 4, y, CREAM);
        }
    }

    // Distances use twice the pixel scale so the centerline lies between
    // texels on all four approaches. Bed, wheel ruts and curbs meet at seams.
    pub(super) fn lane(&mut self, mask: usize) {
        for y in 0i32..32 {
            for x in 0i32..32 {
                let a = (2 * x - 31).abs();
                let b = (2 * y - 31).abs();
                let mut d = a.max(b);
                if mask & if y < 16 { 1 } else { 4 } != 0 {
                    d = d.min(a);
                }
                if mask & if x < 16 { 8 } else { 2 } != 0 {
                    d = d.min(b);
                }
                let grit = (x * 131 + y * 223 + x * y * 19) % 31;
                let row = y / 4;
                let col = (x + row % 2 * 4) / 8;
                let offset = (x + row % 2 * 4) % 8;
                let tile = (row * 11 + col * 17) % 5;
                let color = match d {
                    1..=9 if y % 4 == 0 || offset == 0 => {
                        if grit < 6 {
                            0x94725c
                        } else {
                            0xad825f
                        }
                    }
                    1..=9 if y % 4 == 1 && offset < 6 => {
                        if tile % 2 == 1 {
                            0xf0d399
                        } else {
                            0xffdfa5
                        }
                    }
                    1..=9 => [0xd7a96e, 0xdfb783, 0xcba26e, 0xe4bf86, 0xd4ae81][tile as usize],
                    11 => {
                        if grit < 6 {
                            0xa07950
                        } else {
                            0xba9164
                        }
                    }
                    13 => 0x81583f,
                    15 if (x + y) % 5 != 0 => {
                        if x + y < 32 {
                            0xe1bd82
                        } else {
                            0xb98f67
                        }
                    }
                    17 if grit < 20 => 0x725440,
                    19 if grit < 4 => 0xab9357,
                    _ => continue,
                };
                self.dot(x, y, color);
            }
        }
    }
}
