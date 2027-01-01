// SPDX-License-Identifier: Apache-2.0
//! Two small disjoint sheets cut from the original 32x32 calamity cells.
//! A mirrored half face leaves a vertical cleft for the nasal ridge.
use super::{Color, Pen, CREAM, INK, LIGHT};

impl Pen {
    fn scales(&mut self, (x, y): (i32, i32), palette: [Color; 7], mirror: bool, rows: &[&str]) {
        for (j, row) in rows.iter().enumerate() {
            for (i, token) in row.bytes().enumerate() {
                if token == b'.' {
                    continue;
                }
                let color = palette[(token - b'0') as usize];
                let y = y + j as i32;
                self.dot(x + i as i32, y, color);
                if mirror {
                    self.dot(17 - x - i as i32, y, color);
                }
            }
        }
    }

    pub(super) fn dragon(&mut self) {
        let fire = [INK, 0x651735, 0xb32939, 0xf04a28, 0xff992d, CREAM, LIGHT];
        // Ivory temple horns, ember eyes and an independently hinged jaw.
        self.scales(
            (1, 1),
            fire,
            true,
            &[
                ".0.....0", ".060..04", "..050.03", "0.054043", "03044232", ".0432233", ".0234343",
                "..010034", ".0325603", "..011022", ".0203544", "..065210", "...60000", "...02522",
                "....0334", ".....000",
            ],
        );
        // Nested scales repeat down the neck and tail.
        self.scales(
            (19, 1),
            fire,
            false,
            &[
                "..0..00..0..",
                ".0500440050.",
                ".0254333520.",
                "002334433200",
                "043123321340",
                ".0430000340.",
                "023245543220",
                ".0123443210.",
                "..02122120..",
                "..03211230..",
                "...032230...",
                "....0110....",
                ".....00.....",
            ],
        );
        // Wing finger bones, hot upper edge and scalloped membrane.
        self.scales(
            (1, 19),
            fire,
            false,
            &[
                "...........00......",
                "........000560.....",
                "......004554400....",
                "....004433243340...",
                "...05433214232340..",
                "..0433212123221340.",
                ".04332121021211130.",
                "0433212110211000120",
                "0321021000100...010",
                "0210010...10.....00",
                "010..00...0........",
                "00.................",
            ],
        );
        // A separate hooked weapon, severable in the simulation.
        self.scales(
            (22, 17),
            fire,
            false,
            &[
                "..0...0..",
                "..020020.",
                "..032230.",
                "0.0243200",
                "040354030",
                ".0345430.",
                ".0256540.",
                "..025530.",
                "...02540.",
                "....0540.",
                "....0540.",
                "...0540..",
                "..0500...",
                ".00......",
            ],
        );
    }

    pub(super) fn skitter(&mut self) {
        let flint = [
            0x191730, 0x363153, 0x395777, 0x198b96, 0x58dfcd, 0xc0fff0, LIGHT,
        ];
        // Two ranks of luminous eyes, split shell and bone mouthparts.
        self.scales(
            (1, 1),
            flint,
            true,
            &[
                "0......0", "040..044", ".0304543", ".0433212", "00454434", "01234423", "02312100",
                "03200460", ".1045003", ".0200154", "..020021", "..050101", "...0500.", "....0...",
            ],
        );
        self.scales(
            (19, 1),
            flint,
            false,
            &[
                "....0000....",
                "..00455400..",
                ".0433222340.",
                "045432122340",
                "034544332230",
                "023445422110",
                "012233211010",
                "000121100020",
                "054000004430",
                ".0344433210.",
                ".0122321110.",
                "..00111000..",
                "....0000....",
            ],
        );
        // Right pincer catches a bright edge on the curved inner blade.
        self.scales(
            (1, 17),
            flint,
            false,
            &[
                "..000.........",
                ".05430..00....",
                "00322100440...",
                "042121354430..",
                "0344334322310.",
                ".0345432112300",
                "..034301011120",
                "..01230.023310",
                ".01230..045420",
                ".0340...04530.",
                ".040...05430..",
                ".00...05430...",
                "....065300....",
                "...0000.......",
            ],
        );
        self.scales(
            (17, 17),
            flint,
            false,
            &[
                "......00......",
                ".....0540.....",
                "....054340....",
                "...04321230...",
                ".0043100130...",
                "043210..0230..",
                "01100....030..",
                ".00......0210.",
                "..........040.",
                "..........0230",
                "...........050",
                "...........050",
                "..........050.",
                "..........00..",
            ],
        );
    }
}
