// SPDX-License-Identifier: Apache-2.0
//! The right 24 × 32 pixels store a body on a common ground line. The left
//! eight pixels are two separate wardrobe cutouts, drawn only on demand.
use super::{Pen, BEAM, CREAM, DARK, HONEY, INK, LIGHT, SHALE, STONE, WOOD};
use crate::presentation::figures::Piece;

const STEEL: u32 = 0x8195a3;
const EDGE: u32 = 0xd4e9df;
const FLAX: u32 = 0xe0bb89;
const COAL: u32 = 0x302436;
const COPPER: u32 = 0xad562e;
const RUSSET: u32 = 0x914533;

impl Pen {
    pub(super) fn person(&mut self, body: usize, back: bool) {
        let (skin, shade, rim) = [
            (0xe69a65, 0xa95339, 0xffd69a),
            (0xd58b69, 0x924138, 0xffcc99),
            (0xf5c491, 0xc37765, 0xffe6bb),
            (0x8eaf4b, 0x486637, 0xd1e283),
            (0xcc9ecf, 0x884c81, 0xfacddf),
        ][body];
        let width = [5, 8, 4, 8, 5][body];
        let shoulder = [14, 16, 13, 13, 15][body];
        let eye = [9, 13, 8, 10, 10][body];
        let (hem, coat, seam) = [
            (0x58403f, 0xbc6943, 0xffcf86),
            (0x392c40, 0x685568, 0xcc9659),
            (0x0f3443, 0x197562, 0x82cf8c),
            (0x492538, 0x904339, 0xed985d),
            (0x411c4e, 0x80549e, 0xeacbd6),
        ][body];
        // An offset toe and heel give the two boots different contact points.
        for d in [-1, 1] {
            let x = 20 + d * if body == 1 || body == 3 { 4 } else { 3 };
            self.rect(x - 2, 21, x + 1, 26, INK);
            self.rect(x - 1, 21, x, 24, if d < 0 { SHALE } else { DARK });
            self.line(x - 1, 24, x, 24, WOOD);
            self.rect(x - 2, 25, x + 2, 26, COAL);
            self.line(x - 1, 25, x + 1, 25, if d < 0 { BEAM } else { RUSSET });
            self.dot(x + 1, 25, FLAX);
        }
        // Distinct mantles over a split hem. Culture-specific insignia and
        // work gear are fitted after the base silhouette survives culling.
        if body == 2 {
            for i in 0..10 {
                self.line(16 - i / 3, 13 + i, 18, 13 + i, hem);
                self.dot(17 - i / 3, 13 + i, 0x40a17b);
            }
            self.line(14, 20, 12, 24, hem);
            self.line(15, 20, 14, 23, seam);
        }
        let belt = if body == 1 { 21 } else { 19 };
        self.rect(20 - width, shoulder, 20 + width, 22, INK);
        self.rect(21 - width, shoulder, 19 + width, 21, hem);
        self.rect(22 - width, shoulder + 1, 20 + width / 2, 21, coat);
        self.line(21 - width, 21, 19 + width, 21, seam);
        self.line(21 - width, belt, 19 + width, belt, COAL);
        self.rect(20, belt, 21, belt, HONEY);
        for d in [-1, 1] {
            let x = 20 + d * width;
            let low = if body == 3 { 23 } else { 21 };
            self.oval(
                x,
                shoulder + 2,
                if body == 3 && d < 0 { 3 } else { 2 },
                3,
                INK,
            );
            self.oval(x, shoulder + 1, 2, 2, hem);
            self.line(x - 1, shoulder, x + 1, shoulder, coat);
            self.line(x - 1, shoulder - 1, x, shoulder - 1, seam);
            self.rect(x - 1, shoulder + 3, x + 1, low, INK);
            self.rect(
                x - 1,
                shoulder + 3,
                x,
                low - 1,
                if body == 3 { skin } else { FLAX },
            );
            self.line(x - 1, low - 3, x + 1, low - 3, BEAM);
            self.dot(x, low, shade);
            self.dot(x, low - 1, skin);
            if body == 1 || body == 3 {
                self.rect(x - 2, shoulder + 2, x + 1, shoulder + 4, COAL);
                self.line(
                    x - 2,
                    shoulder + 2,
                    x + 1,
                    shoulder + 2,
                    if body == 3 { FLAX } else { STEEL },
                );
                self.dot(x - 1, shoulder + 3, HONEY);
            }
        }
        if back {
            self.rect(22 - width, shoulder + 1, 18 + width, 20, hem);
            self.line(20 - width / 2, shoulder, 20 + width / 2, 20, BEAM);
            self.line(21 - width / 2, shoulder, 21 + width / 2, 20, FLAX);
        }
        let cheek = [5, 6, 4, 7, 5][body];
        self.oval(20, eye - 1, cheek + 1, 5, INK);
        self.rect(20 - cheek, eye - 3, 20 + cheek, eye + 3, COAL);
        self.rect(21 - cheek, eye - 3, 19 + cheek, eye + 3, shade);
        self.rect(22 - cheek, eye - 3, 20 + cheek, eye + 2, skin);
        self.line(20 + cheek, eye - 2, 20 + cheek, eye, rim);
        if !back {
            self.dot(21 - cheek, eye, skin);
            self.line(20 + cheek, eye + 1, 21 + cheek, eye + 1, shade);
            self.dot(20 + cheek, eye + 1, rim);
            self.line(21, eye + 3, 22, eye + 3, DARK);
        }
        match body {
            // A mop of sunlit curls, cheek and turned collar.
            0 => {
                for (x, y, r) in [(16, 6, 3), (19, 5, 4), (23, 5, 3), (15, 9, 2)] {
                    self.oval(x, y, r, r, COAL);
                    self.oval(x - 1, y, r - 1, r - 1, 0xa55339);
                    self.line(x - 2, y - 1, x - 1, y - 2, 0xfaa963);
                }
                if back {
                    self.oval(20, 8, 6, 5, COAL);
                    for x in [16, 19, 22] {
                        self.line(x, 7, x + 2, 10, 0x703635);
                    }
                } else {
                    self.line(16, 9, 16, 11, skin);
                    self.dot(17, 11, shade);
                    self.dot(21, 11, shade);
                }
                self.line(16, 13, 20, 15, FLAX);
                self.line(21, 15, 24, 13, CREAM);
            }
            // Heavy copper brows, cheek plates and two bound beard braids.
            1 => {
                self.oval(20, 9, 7, 4, COAL);
                self.oval(20, 9, 6, 3, COPPER);
                self.line(14, 10, 26, 10, 0x512c35);
                self.line(14, 9, 26, 9, HONEY);
                self.dot(20, 9, LIGHT);
                if back {
                    self.rect(14, 11, 26, 16, 0x673737);
                    for x in [16, 20, 24] {
                        self.line(x, 11, x + 1, 16, COPPER);
                    }
                } else {
                    self.line(18, 12, 20, 12, INK);
                    self.line(24, 12, 26, 12, INK);
                    self.oval(22, 15, 2, 1, 0xf6a574);
                    self.line(21, 14, 23, 14, CREAM);
                    for x in [17, 23] {
                        self.oval(x, 18, 3, 4, COAL);
                        self.oval(x, 18, 2, 3, COPPER);
                        self.line(x - 1, 16, x, 18, HONEY);
                        self.line(x, 18, x - 1, 19, WOOD);
                        self.line(x - 1, 20, x + 1, 20, HONEY);
                        self.dot(x, 20, LIGHT);
                    }
                    self.line(21, 16, 18, 17, 0xffb451);
                    self.line(23, 16, 25, 17, 0xffb451);
                }
            }
            // Spear-shaped ear, platinum fringe, jointed braid and leaf clasp.
            2 => {
                self.oval(19, 5, 6, 4, 0x5a4343);
                self.oval(19, 4, 5, 3, 0xe9ae65);
                self.line(14, 5, 20, 2, LIGHT);
                self.line(17, 6, 23, 3, CREAM);
                if back {
                    self.oval(20, 8, 5, 5, FLAX);
                    self.line(18, 7, 19, 11, CREAM);
                    self.line(22, 6, 21, 11, WOOD);
                }
                for y in 0..5 {
                    let x = 15 - y / 2;
                    self.oval(x, 9 + y * 2, 1, 2, WOOD);
                    self.dot(x, 8 + y * 2, LIGHT);
                }
                for (d, l) in [(-1, 10), (1, if back { 9 } else { 6 })] {
                    self.line(20 + 4 * d, 10, 20 + l * d, 5, COAL);
                    self.line(20 + 4 * d, 9, 20 + l * d, 5, rim);
                    self.line(20 + 4 * d, 8, 20 + (l - 1) * d, 5, skin);
                    self.dot(20 + 5 * d, 10, HONEY);
                }
                self.line(15, 12, 19, 14, seam);
                self.dot(19, 14, LIGHT);
            }
            // A high knot, oversized ears, a projecting lower jaw and tusks.
            3 => {
                self.oval(17, 4, 4, 3, COAL);
                self.oval(16, 3, 2, 2, 0xc4674b);
                self.line(15, 5, 20, 5, HONEY);
                self.oval(19, 6, 6, 2, INK);
                self.line(14, 6, 18, 5, 0x9a4546);
                for d in [-1, 1] {
                    self.line(20 + d * 6, 11, 20 + d * 10, 7, shade);
                    self.line(20 + d * 6, 10, 20 + d * 10, 7, skin);
                    self.dot(20 + d * 8, 10, CREAM);
                }
                if back {
                    self.rect(15, 8, 24, 11, 0x364333);
                    self.line(16, 9, 21, 10, 0x667342);
                } else {
                    self.rect(17, 13, 27, 16, COAL);
                    self.rect(18, 14, 26, 15, shade);
                    self.line(19, 15, 25, 15, skin);
                    self.line(17, 8, 20, 9, COAL);
                    self.line(24, 9, 26, 8, COAL);
                    for x in [18, 25] {
                        self.line(x, 11, x, 14, LIGHT);
                        self.line(x + 1, 13, x + 1, 14, FLAX);
                    }
                }
            }
            _ => {
                if back {
                    self.rect(16, 9, 24, 14, 0x743978)
                }
                self.oval(20, 6, 8, 4, COAL);
                self.oval(20, 5, 7, 3, 0xbe5491);
                self.line(12, 8, 28, 8, 0xffc5a3);
                for x in [16, 22, 25] {
                    self.dot(x, 4, CREAM);
                }
            }
        }
        // Lay eyes over the fringe. Keep a catchlight at phone scale.
        if !back {
            for x in [19, 18 + cheek] {
                self.line(x - 1, eye - 1, x, eye - 1, COAL);
                self.rect(x, eye, x + 1, eye + 1, INK);
                self.line(
                    x - 1,
                    eye,
                    x - 1,
                    eye + 1,
                    if body == 3 { 0xffcb55 } else { LIGHT },
                );
                self.dot(x, eye, LIGHT);
            }
        }
        let slot = 4 * body + 2 * usize::from(back);
        self.accessory(Piece::ALL[slot], 0);
        self.accessory(Piece::ALL[slot + 1], 16);
    }
}

impl Pen {
    fn accessory(&mut self, item: Piece, y: i32) {
        use Piece::*;
        match item {
            Axe | Pick | Hammer | Sickle => {
                self.rect(2, y + 4, 4, y + 14, INK);
                self.line(3, y + 4, 3, y + 13, WOOD);
                self.dot(3, y + 12, CREAM);
                match item {
                    Axe => {
                        self.rect(1, y + 3, 6, y + 6, INK);
                        self.rect(3, y + 2, 6, y + 7, SHALE);
                        self.rect(3, y + 3, 5, y + 6, STEEL);
                        self.line(5, y + 2, 6, y + 5, EDGE);
                        self.line(6, y + 5, 5, y + 7, LIGHT);
                        self.dot(2, y + 4, HONEY);
                    }
                    Pick => {
                        self.line(1, y + 5, 3, y + 2, INK);
                        self.line(3, y + 2, 6, y + 5, INK);
                        self.rect(2, y + 2, 5, y + 4, SHALE);
                        self.line(1, y + 6, 2, y + 3, STEEL);
                        self.line(2, y + 3, 4, y + 2, EDGE);
                        self.line(4, y + 2, 6, y + 5, STEEL);
                        self.dot(3, y + 4, HONEY);
                    }
                    Hammer => {
                        self.rect(1, y + 1, 6, y + 6, INK);
                        self.rect(2, y + 2, 5, y + 5, STONE);
                        self.line(2, y + 2, 5, y + 2, LIGHT);
                        self.line(3, y + 3, 3, y + 5, WOOD);
                        self.line(5, y + 3, 5, y + 5, HONEY);
                    }
                    _ => {
                        self.rect(2, y + 4, 4, y + 7, BEAM);
                        self.line(3, y + 6, 6, y + 4, SHALE);
                        self.line(3, y + 7, 6, y + 5, EDGE);
                        self.line(6, y + 5, 6, y + 2, CREAM);
                        self.line(6, y + 2, 2, y + 1, LIGHT);
                        self.dot(3, y + 8, HONEY);
                    }
                }
            }
            Basket => {
                self.oval(3, y + 7, 2, 5, INK);
                self.oval(3, y + 7, 1, 4, BEAM);
                self.line(2, y + 6, 1, y + 2, 0xbde260);
                self.line(4, y + 7, 6, y + 3, 0x80b43e);
                self.rect(1, y + 6, 6, y + 13, INK);
                self.rect(2, y + 7, 5, y + 12, WOOD);
                self.line(1, y + 7, 6, y + 7, CREAM);
                for i in [9, 11] {
                    self.line(2, y + i, 5, y + i, BEAM);
                    self.dot(3, y + i, HONEY);
                }
            }
            Dawn | Slate | Leaf | Ember | Lantern => {
                let colors = super::ROOFS[item as usize - Dawn as usize];
                self.rect(1, y + 2, 6, y + 11, INK);
                self.rect(1, y + 2, 5, y + 10, colors[1]);
                self.line(1, y + 2, 5, y + 2, colors[3]);
                self.line(2, y + 3, 2, y + 12, colors[2]);
                self.line(3, y + 12, 1, y + 14, colors[1]);
                self.line(4, y + 11, 6, y + 13, colors[0]);
                match item {
                    Dawn => {
                        self.oval(3, y + 6, 2, 2, HONEY);
                        self.dot(3, y + 5, LIGHT);
                    }
                    Slate => {
                        self.rect(2, y + 5, 4, y + 8, EDGE);
                        self.line(3, y + 6, 3, y + 7, SHALE);
                    }
                    Leaf => {
                        self.line(2, y + 8, 5, y + 4, LIGHT);
                        self.line(2, y + 5, 2, y + 7, colors[3]);
                    }
                    Ember => {
                        self.line(2, y + 5, 3, y + 9, HONEY);
                        self.line(3, y + 9, 5, y + 4, CREAM);
                    }
                    _ => {
                        self.oval(3, y + 7, 2, 3, colors[3]);
                        self.line(3, y + 6, 3, y + 8, LIGHT);
                    }
                }
            }
            Hide | Leather | Scale | Plate | Hood | Cap | Helm | Sallet => {
                let (shade, base, rim) = [
                    (0x562d37, 0x995236, FLAX),
                    (0x532641, COPPER, HONEY),
                    (0x37415c, STEEL, EDGE),
                    (0x293647, 0x587e8e, 0xffd971),
                ][(item as usize - Hide as usize) % 4];
                if (item as usize) < Hood as usize {
                    self.rect(1, y + 1, 6, y + 13, INK);
                    self.rect(1, y + 2, 5, y + 11, shade);
                    self.rect(2, y + 2, 5, y + 9, base);
                    for j in [3, 6, 9] {
                        self.line(2, y + j, 5, y + j, shade);
                        self.line(2, y + j - 1, 4, y + j - 1, rim);
                        if item == Scale {
                            self.dot(2 + j % 2, y + j, EDGE);
                        }
                    }
                    self.dot(3, y + 11, HONEY);
                } else {
                    self.rect(1, y + 5, 6, y + 13, INK);
                    self.rect(2, y + 2, 5, y + 10, shade);
                    self.rect(2, y + 4, 4, y + 8, base);
                    self.line(2, y + 3, 4, y + 3, rim);
                    self.line(1, y + 11, 6, y + 11, rim);
                    if item == Sallet || item == Helm {
                        self.line(3, y + 2, 3, y + 10, rim);
                        self.dot(3, y + 10, LIGHT);
                    }
                }
            }
            Satchel => {
                self.rect(1, y + 2, 6, y + 13, INK);
                self.rect(2, y + 3, 5, y + 12, BEAM);
                self.rect(1, y + 3, 5, y + 6, WOOD);
                self.line(1, y + 3, 5, y + 3, FLAX);
                self.line(3, y + 6, 3, y + 8, HONEY);
                self.dot(3, y + 6, CREAM);
            }
            Wrap => {
                self.rect(1, y + 1, 6, y + 13, DARK);
                self.rect(1, y + 2, 5, y + 12, FLAX);
                self.line(1, y + 3, 5, y + 5, LIGHT);
                self.line(1, y + 8, 5, y + 10, LIGHT);
                self.dot(4, y + 7, RUSSET);
            }
        }
    }
}
