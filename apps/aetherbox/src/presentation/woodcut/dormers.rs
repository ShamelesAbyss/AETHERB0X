// SPDX-License-Identifier: Apache-2.0
//! Four 16 px crops per existing atlas slot, three used. Leave one clear
//! texel on every edge of each crop so a neighbour can never colour an eave.
use super::*;

impl Pen {
    pub(super) fn dormers(&mut self, frame: F) {
        if frame == F::TownDormers {
            // Dawnfolk • fired tile, crossed timber and two warm shutters.
            self.window(
                0,
                0,
                ROOFS[0],
                [
                    "......##......",
                    ".....#43#.....",
                    "....#4332#....",
                    "...#432232#...",
                    "..#43211222#..",
                    ".#4321ww1222#.",
                    "#4331w##w1222#",
                    "#221w#ww#w111#",
                    ".##ww####ww##.",
                    "..#b#ll#ll#b#.",
                    "..#b#hh#hh#b#.",
                    "..#w#hh#hh#w#.",
                    "..#bbwwwwbbb#.",
                    "..###########.",
                ],
            );
            // Stonekin • cold, stepped ashlar with a divided amber grille.
            self.window(
                16,
                0,
                ROOFS[1],
                [
                    "...########...",
                    "...#444433#...",
                    "...#321123#...",
                    ".############.",
                    ".#4443444333#.",
                    ".#3313331222#.",
                    "##############",
                    "#443333333322#",
                    "#21########12#",
                    ".#3#ll33ll#2#.",
                    ".#2#hw22wh#2#.",
                    ".#1#hh11hh#1#.",
                    ".#4443333322#.",
                    ".############.",
                ],
            );
            // Emberborn • ivory horns bracketing the scarlet hide awning.
            self.window(
                0,
                16,
                ROOFS[3],
                [
                    ".#..........#.",
                    "#l#........#l#",
                    "#w#........#w#",
                    "#wl#..##..#lw#",
                    "#hw##4332##wh#",
                    ".#h#432223#h#.",
                    "..#43211222#..",
                    ".#4331112222#.",
                    "#443333332222#",
                    "##11######11##",
                    "..#2#llll#2#..",
                    "..#1#whhw#1#..",
                    "..#b#hhhh#b#..",
                    "..##########..",
                ],
            );
        } else {
            // Verdant • a folded leaf and swept eaves over an arched light.
            self.window(
                0,
                0,
                ROOFS[2],
                [
                    "........###...",
                    "......##43#...",
                    ".....#443#....",
                    "....#4322#....",
                    "....#4332#....",
                    "...#443332#...",
                    "..#43311232#..",
                    "##4331ww1223##",
                    "#4331#ll#1223#",
                    "#331#llll#122#",
                    ".##1#wwww#1##.",
                    "...#2#hh#2#...",
                    "...#12##21#...",
                    "....######....",
                ],
            );
            // Lantern Kin • a spotted cap sheltering a pendant pearl.
            self.window(
                16,
                0,
                ROOFS[4],
                [
                    "....#####.....",
                    "..##44333#....",
                    ".#44ll3332#...",
                    ".#433333ll2#..",
                    "#34w33222222#.",
                    "#332222113322#",
                    "#211144441111#",
                    ".##44333322##.",
                    "...##211##....",
                    "....#1ll1#....",
                    "....#wllw#....",
                    "....#4ww4#....",
                    "...#221122#...",
                    "..##########..",
                ],
            );
            // Rivetkin • paired brass flues and a verdigris porthole.
            self.window(
                0,
                16,
                [0x203449, 0x17605e, 0x4eab93, 0xa7f2cc],
                [
                    ".#####........",
                    ".#wbh#........",
                    ".#hhh#..#####.",
                    "..#hb#..#wbh#.",
                    "..#hb#..#hhh#.",
                    ".##hb####hb#..",
                    ".#4433333hb##.",
                    "#4333hhhh322#.",
                    "#33hhl##lhh22#",
                    "#32h#4ll4#h22#",
                    "#21h#3443#h12#",
                    "#111hh##hh111#",
                    "#hbbbhhhhbbbh#",
                    "##############",
                ],
            );
        }
    }

    fn window(&mut self, x: i32, y: i32, roof: [Color; 4], rows: [&str; 14]) {
        for (v, row) in rows.iter().enumerate() {
            debug_assert_eq!(row.len(), 14);
            for (u, mark) in row.bytes().enumerate() {
                let color = match mark {
                    b'.' => continue,
                    b'#' => INK,
                    b'b' => BEAM,
                    b'h' => HONEY,
                    b'w' => CREAM,
                    b'l' => LIGHT,
                    b'1'..=b'4' => roof[(mark - b'1') as usize],
                    _ => unreachable!("invalid dormer mark"),
                };
                self.dot(x + 1 + u as i32, y + 1 + v as i32, color);
            }
        }
    }
}
