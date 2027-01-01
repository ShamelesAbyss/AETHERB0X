// SPDX-License-Identifier: Apache-2.0
//! Five six-pixel crests share the top halves of four head pieces and the
//! bandage cell. A fully transparent row separates each crest from its kit.
use super::{Pen, CREAM, DARK, HONEY, INK, LIGHT};
use crate::presentation::figures::Piece;

impl Pen {
    fn stamp(&mut self, y: i32, swatch: [u32; 6], rows: &[&str]) {
        for (j, row) in rows.iter().enumerate() {
            for (i, c) in row.bytes().enumerate() {
                if c != b'.' {
                    self.dot(1 + i as i32, y + j as i32, swatch[(c - b'0') as usize]);
                }
            }
        }
    }

    pub(super) fn protection(&mut self, item: Piece, top: i32) {
        use Piece::*;
        let hide = [INK, 0x5d3542, 0x96523b, 0xd87f39, 0xffcd79, CREAM];
        let boiled = [INK, 0x531d34, 0xae3638, 0xe86839, 0xffbe54, LIGHT];
        let iron = [INK, 0x373758, 0x476081, 0x7999ae, 0xaadee4, LIGHT];
        let gilt = [INK, 0x263345, 0x496581, 0x94b3ba, 0xffb638, LIGHT];
        let y = top + 1;
        match item {
            Hide => self.stamp(
                y,
                hide,
                &[
                    "00..00", "030030", "042240", "135531", "012210", "030030", "024420", "014410",
                    "023320", "104401", "005500", "031130", "021120", ".0..0.",
                ],
            ),
            Leather => self.stamp(
                y,
                boiled,
                &[
                    ".0..0.", "040040", "023320", "145541", "032230", "012210", "123321", "042240",
                    "014410", "141141", "005500", "042240", "031130", ".0..0.",
                ],
            ),
            Scale => self.stamp(
                y,
                iron,
                &[
                    ".0000.", "034430", "050050", "233332", "145541", "012210", "134431", "241142",
                    "012210", "143341", "054450", "012210", "031130", ".0..0.",
                ],
            ),
            Plate => self.stamp(
                y,
                gilt,
                &[
                    "00..00", "045540", "042240", "355332", "243321", "142241", "014410", "042240",
                    "131131", "014410", "104401", "045540", "042240", "00..00",
                ],
            ),
            Hood | Cap | Helm | Sallet | Wrap => {
                // Sun fan, blue horn, leaves, flame and a violet lantern.
                let (dye, crest) = match item {
                    Hood => (
                        [INK, 0x993323, 0xec6820, HONEY, CREAM, LIGHT],
                        ["..44..", "5.33.5", "443344", "133331", ".2552.", ".0110."],
                    ),
                    Cap => (
                        [INK, 0x28456a, 0x20779b, 0x56b2c6, 0xbef3ee, LIGHT],
                        ["5....5", "4....4", "34..43", ".3553.", ".2442.", ".0110."],
                    ),
                    Helm => (
                        [INK, 0x125845, 0x219550, 0x82c84a, 0xe6f685, LIGHT],
                        ["...5..", "4.43.5", "343.43", ".3533.", "23342.", ".0110."],
                    ),
                    Sallet => (
                        [INK, 0x831847, 0xdb2039, 0xff5e27, HONEY, LIGHT],
                        ["...5..", ".243.2", "243..4", "235342", ".1442.", ".0110."],
                    ),
                    _ => (
                        [INK, 0x5c2251, 0xab3c85, 0xef77bb, 0xffcf8b, LIGHT],
                        ["..44..", ".4334.", "335533", "213312", ".1441.", ".0110."],
                    ),
                };
                self.stamp(y, dye, &crest);
                let (metal, shape) = match item {
                    Hood => (
                        hide,
                        [
                            "..00..", ".0330.", "032230", "242212", "143311", "023320", "0....0",
                        ],
                    ),
                    Cap => (
                        boiled,
                        [
                            "..00..", ".0440.", "043321", "233321", "151141", "144441", "0....0",
                        ],
                    ),
                    Helm => (
                        iron,
                        [
                            ".0000.", "035430", "043321", "232321", "145541", "030030", "0....0",
                        ],
                    ),
                    Sallet => (
                        gilt,
                        [
                            ".0440.", "034421", "053321", "154431", "044440", "031130", "0....0",
                        ],
                    ),
                    _ => (
                        [DARK, 0xaf2340, 0xdf9072, 0xe7b778, CREAM, LIGHT],
                        [
                            "000000", "044440", "055550", "041140", "031140", "045540", "000000",
                        ],
                    ),
                };
                self.stamp(top + 8, metal, &shape);
            }
            _ => unreachable!("packed armor cell"),
        }
    }
}
