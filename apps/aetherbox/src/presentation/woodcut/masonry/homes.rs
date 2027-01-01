// SPDX-License-Identifier: Apache-2.0
//! Five architectural families at the native 32-pixel scale. The same four
//! frames per culture serve the world, building sites and fortified crests.
//! Pattern, profile and negative space survive even without heraldic colour.
use super::*;

const ICE: u32 = 0xa7d8e7;
const SILVER: u32 = 0xd9faf4;
const FIR: u32 = 0x11433e;
const COAL: u32 = 0x2b2737;
const FLAME: u32 = 0xff6b27;

impl Pen {
    pub(in super::super) fn home(&mut self, culture: usize, pose: usize) {
        match culture {
            0 => self.borough(pose),
            1 => self.crag(pose),
            2 => self.arbor(pose),
            3 => self.stockade(pose),
            4 => self.lantern_nest(pose),
            _ => unreachable!("uncatalogued roof"),
        }
    }

    // The plume in townscape starts directly above this lintel. The two
    // living roof families have neither smokestacks nor plumes.
    fn flue(&mut self, v: usize, rim: u32) {
        let x = [0, 24, 23, 25][v];
        let y = [0, 8, 3, 7][v];
        self.rect(x - 1, y, x + 2, 18, INK);
        self.rect(x, y + 1, x + 1, 18, SLATE);
        self.line(x, y + 2, x, 16, MARBLE);
        self.rect(x - 2, y, x + 2, y + 1, DARK);
        self.line(x - 2, y, x + 2, y, rim);
    }

    fn tiled_gable(&mut self, x: i32, y: i32, w: i32) {
        let [dark, red, rust, gold] = ROOFS[0];
        for i in 0..=w {
            let t = y + i;
            self.line(x - i, t, x + i, t, INK);
            if i >= 1 {
                self.line(x - i + 1, t, x, t, if i % 3 == 0 { red } else { rust });
                self.line(x + 1, t, x + i - 1, t, if i % 3 == 0 { dark } else { red });
                self.dot(x - i + 1, t, gold);
                self.dot(x + i - 1, t, dark);
            }
        }
        self.line(x - w, y + w + 1, x + w, y + w + 1, DARK);
        self.line(x - w + 1, y + w, x + w - 1, y + w, CREAM);
    }

    // Dawnfolk. A rose window between crenellated towers, cross-braced
    // cottages, a miller's loft and a striped shopfront under paired gables.
    fn borough(&mut self, v: usize) {
        let [plaster, side, beam, trim] = WALLS[0];
        if v == 0 {
            self.curb(2, 29, 23);
            self.rect(5, 10, 26, 23, INK);
            self.rect(7, 11, 24, 23, CHALK);
            self.rect(20, 11, 24, 23, MARBLE);
            for x in [6, 25] {
                self.bastion(x, 7);
            }
            self.rect(10, 8, 21, 18, BEAM);
            self.rect(11, 8, 20, 16, PEARL);
            self.tiled_gable(16, 3, 7);
            self.oval(16, 14, 3, 3, INK);
            self.oval(16, 14, 2, 2, 0x39669d);
            for d in [-1, 1] {
                self.dot(16 + d, 14, HONEY);
                self.dot(16, 14 + d, HONEY);
                self.line(16 + 5 * d, 17, 16 + 5 * d, 22, ROOFS[0][1]);
            }
            self.dot(16, 14, LIGHT);
            self.line(16, 1, 16, 6, INK);
            self.rect(17, 1, 22, 3, ROOFS[0][1]);
            self.line(17, 1, 23, 1, HONEY);
            self.dot(22, 2, CREAM);
            self.doorway(0, 16, 18);
            return;
        }
        let l = [0, 6, 8, 4][v];
        let r = [0, 25, 24, 27][v];
        self.curb(l - 1, r + 1, 23);
        self.rect(l, 13, r, 23, BEAM);
        self.rect(l + 1, 14, r - 1, 23, plaster);
        self.rect(20, 14, r - 1, 23, side);
        for x in [l, 13, 19, r - 1] {
            self.rect(x, 14, x + 1, 24, beam);
            self.line(x, 14, x, 23, WOOD);
        }
        for x in [l + 1, 20] {
            self.line(x, 15, x + 4, 19, beam);
            self.line(x + 4, 15, x, 19, beam);
        }
        self.line(l, 18, r, 18, BEAM);
        self.pane(l + 3, 20);
        self.pane(r - 4, 20);
        self.doorway(0, 16, 19);
        self.flue(v, trim);
        match v {
            1 => {
                self.tiled_gable(15, 4, 11);
                self.oval(15, 11, 2, 2, DARK);
                self.oval(15, 11, 1, 1, HONEY);
                self.oval(7, 24, 4, 1, JADE);
                self.line(5, 23, 9, 23, MOSS);
                self.dot(6, 22, CREAM);
                self.dot(8, 22, 0xff7186);
            }
            2 => {
                self.rect(9, 10, 20, 18, INK);
                self.rect(10, 10, 19, 17, PEARL);
                self.rect(17, 10, 19, 17, side);
                self.tiled_gable(14, 2, 7);
                // Alternating upstream edges give the four sails a handedness.
                for (dx, dy) in [(9i32, 3i32), (-3, 9), (-9, -3), (3, -9)] {
                    let (ox, oy) = (-dy.signum(), dx.signum());
                    for k in 0..=2 {
                        self.line(
                            14 + dx / 3 + ox * k,
                            11 + dy / 3 + oy * k,
                            14 + dx + ox * k,
                            11 + dy + oy * k,
                            [DARK, trim, HONEY][k as usize],
                        );
                    }
                    self.line(14, 11, 14 + dx, 11 + dy, DARK);
                    self.dot(14 + dx + ox, 11 + dy + oy, LIGHT);
                }
                self.oval(14, 11, 2, 2, BEAM);
                self.dot(14, 11, LIGHT);
            }
            _ => {
                self.tiled_gable(21, 5, 8);
                self.tiled_gable(11, 3, 9);
                for x in [10, 21] {
                    self.pane(x, 13);
                }
                self.rect(4, 17, 27, 20, DARK);
                for x in 4..28 {
                    let top = if (x / 3) % 2 == 0 { CREAM } else { 0xe15936 };
                    self.line(x, 17, x, 18, top);
                    if x % 3 != 0 {
                        self.dot(x, 19, top);
                    }
                }
                self.line(4, 17, 27, 17, HONEY);
            }
        }
    }

    // Stonekin. The house is cut into a scree shelf. A cold stepped lintel,
    // blue mortise joints and paired furnace vents surround a dark tunnel.
    fn crag(&mut self, v: usize) {
        let [rim, blue, slab, light] = ROOFS[1];
        let w = [14, 10, 10, 13][v];
        let top = [2, 10, 5, 8][v];
        self.curb(16 - w, 16 + w, 23);
        for y in top..24 {
            let step = ((y - top) / 3 * 3 + [5, 5, 3, 7][v]).min(w);
            let l = 16 - step;
            let r = 16 + step;
            self.line(l, y, r, y, INK);
            if (y - top) % 3 == 0 {
                self.line(
                    l + 1,
                    y,
                    r - 1,
                    y,
                    if y <= top + 6 { light } else { MARBLE },
                );
                self.line(l + 1, y, 14, y, PEARL);
            } else {
                self.line(l + 1, y, r - 1, y, rim);
                self.line(l + 1, y, 14, y, slab);
                self.line(15, y, r - 2, y, blue);
                for x in (l + 2..r - 1).step_by(5) {
                    self.dot(x, y, if (y - top) % 3 == 2 { SLATE } else { MARBLE });
                }
            }
        }
        if v > 0 {
            self.flue(v, COPPER);
        }
        let depth = [10, 15, 12, 13][v];
        let wide = if v == 0 { 7 } else { 5 };
        for y in depth..=25 {
            let h = (2 + y - depth).min(wide);
            self.line(16 - h, y, 16 + h, y, INK);
            self.dot(16 - h, y, ICE);
            self.dot(16 + h, y, MARBLE);
            if h >= 4 {
                self.dot(17 - h, y, SLATE);
                self.dot(15 + h, y, SHALE);
            }
        }
        self.line(14, depth, 18, depth, SILVER);
        self.oval(16, depth - 2, 2, 2, INK);
        self.oval(16, depth - 2, 1, 1, 0x44ffff);
        self.dot(16, depth - 2, LIGHT);
        for d in [-1, 1] {
            let x = 16 + d * (w - 2);
            let y = [10, 16, 10, 14][v];
            self.rect(x - 2, y, x + 2, 24, COAL);
            self.line(x - 1, y, x - 1, 23, MARBLE);
            self.line(x + 1, y, x + 1, 23, SLATE);
            self.rect(x - 2, y, x + 2, y + 1, slab);
            self.line(x - 2, y, x + 1, y, ICE);
            self.line(x, y + 3, x, 22, FLAME);
            self.line(x, 20, x, 21, LIGHT);
            self.line(x - 2, 23, x + 2, 23, COPPER);
            if v == 0 || v == 2 {
                self.rect(x - 1, y - 4, x + 1, y - 1, INK);
                self.line(x, y - 3, x, y - 1, FLAME);
                self.dot(x, y - 3, HONEY);
            }
        }
        if v == 0 {
            // Amber light deep inside the mine, behind the portal arch.
            for d in [-1, 1] {
                self.line(16 + 3 * d, 16, 16 + 3 * d, 22, SLATE);
                self.line(16 + 3 * d, 16, 16 + 2 * d, 14, ICE);
                self.dot(16 + 2 * d, 19, HONEY);
            }
            self.line(15, 14, 17, 14, MARBLE);
            self.dot(16, 20, FLAME);
        } else if v == 1 {
            self.rect(14, 19, 18, 23, BEAM);
            self.line(16, 19, 16, 23, DARK);
            self.line(14, 19, 18, 19, WOOD);
            self.dot(15, 21, HONEY);
        } else if v == 2 {
            self.line(13, 18, 19, 18, COPPER);
            for x in [14, 16, 18] {
                self.line(x, 16, x, 21, HONEY);
                self.dot(x, 17, LIGHT);
            }
        }
        if v == 3 {
            self.rect(13, 18, 19, 23, 0xa82f26);
            self.oval(16, 21, 3, 2, FLAME);
            self.oval(16, 22, 1, 1, LIGHT);
            for x in [14, 18] {
                self.line(x, 18, x, 23, INK);
            }
        } else {
            for x in [14, 18] {
                self.line(x, 24, x + (x - 16) / 2, 20, COPPER);
            }
        }
        for i in 0..3 {
            self.line(
                13 - i,
                24 + i,
                19 + i,
                24 + i,
                [SLATE, MARBLE, PEARL][i as usize],
            );
        }
    }

    fn silver_leaf(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let [dark, shade, sun, edge] = ROOFS[2];
        for j in 0..=h {
            let t = y + j;
            let a = (w * j * j / (h * h)).max(1);
            let mid = x + (h - j) / 3;
            self.line(mid - a, t, mid + a, t, dark);
            self.line(mid - a, t, mid, t, sun);
            self.line(mid + 1, t, mid + a, t, shade);
            self.dot(mid - a, t, edge);
            self.dot(mid, t, if j % 3 == 0 { SILVER } else { ICE });
            if a > 3 {
                self.dot(mid + 2, t, dark);
            }
        }
        self.line(x - w, y + h, x + w, y + h, FIR);
        for d in [-1, 1] {
            self.line(x + d * w, y + h, x + d * (w + 1), y + h - 2, SILVER);
        }
    }

    // Verdant. Branches share the weight of the elevated terrace. A narrow
    // waist between the stair and deck keeps the stilts legible at a distance.
    fn arbor(&mut self, v: usize) {
        let w = [11, 9, 7, 10][v];
        let deck = [19, 18, 16, 19][v];
        let x = if v == 3 { 13 } else { 16 };
        for d in [-1, 1] {
            let foot = x + 3 * d;
            self.line(x, deck - 1, foot, 26, INK);
            self.line(foot, 25, x + 8 * d, 27, FIR);
            for k in -1..=1 {
                self.line(
                    foot + k,
                    25,
                    x + (w - 1) * d + k,
                    deck - 3,
                    [DARK, BEAM, WOOD][(k + 1) as usize],
                );
            }
            self.line(x + d * (w - 1), deck, x + d * (w - 1), deck + 3, ICE);
            self.dot(x + d * (w - 1), deck + 4, HONEY);
        }
        // Curved branches and the dark underside of two leaf clusters.
        for d in [-1, 1] {
            let cx = x + d * (w - 2);
            let cy = if d < 0 { 9 } else { 11 };
            self.line(x + 2 * d, 24, cx, cy, BEAM);
            self.oval(cx, cy, 4, 4, FIR);
            self.oval(cx - 1, cy - 1, 3, 3, JADE);
            self.line(cx - 3, cy - 2, cx, cy - 3, MOSS);
            self.dot(cx - 2, cy - 1, SILVER);
        }
        self.rect(x - 2, deck, x + 2, 25, BEAM);
        for y in deck + 1..27 {
            let t = x + if y % 2 == 0 { 0 } else { 1 };
            self.line(t - 2, y, t + 1, y, if y % 2 == 0 { HONEY } else { DARK });
        }
        self.rect(x - w + 1, 11, x + w - 1, deck, FIR);
        self.rect(x - w + 2, 12, x + 2, deck - 1, 0x87c89a);
        for k in [-1, 0, 1] {
            let cx = x + k * (w - 3);
            self.oval(cx, deck - 3, 2, 3, FIR);
            self.oval(cx, deck - 3, 1, 2, if k == 0 { HONEY } else { 0x94f8ee });
            self.dot(cx, deck - 4, LIGHT);
        }
        self.line(x - w - 1, deck, x + w + 1, deck, INK);
        self.line(x - w - 1, deck - 1, x + w + 1, deck - 1, SILVER);
        if v == 0 || v == 3 {
            let side = if v == 3 { 24 } else { 7 };
            self.rect(side - 2, 9, side + 2, 18, FIR);
            self.line(side, 10, side, 16, HONEY);
            self.silver_leaf(side, 5, 5, 6);
            if v == 0 {
                self.silver_leaf(24, 4, 5, 7);
            }
        }
        self.silver_leaf(x, [1, 6, 2, 5][v], w - 1, [11, 7, 9, 8][v]);
        self.line(x - 1, deck - 6, x + 1, deck - 6, SILVER);
        let tip = x + 3;
        let y = if v == 2 { 3 } else { 5 };
        self.line(tip, y + 1, tip + 4, y - 2, JADE);
        self.dot(tip + 4, y - 2, MOSS);
        for d in [-1, 1] {
            let cx = x + (w - 2) * d;
            self.oval(cx, deck + 1, 3, 2, FIR);
            self.oval(cx - 1, deck, 2, 1, JADE);
            self.dot(cx - 1, deck, 0xffb0d1);
            self.dot(cx + 1, deck + 1, MOSS);
        }
    }

    // Emberborn. Stretched red hides, riveted black iron, inward-facing
    // tusks and staggered timber defences built into the actual lot.
    fn stockade(&mut self, v: usize) {
        let [black, ruby, red, ochre] = ROOFS[3];
        let w = [13, 10, 9, 12][v];
        let top = [4, 9, 5, 9][v];
        let mid = [16, 14, 16, 18][v];
        self.rect(17 - w, 16, 15 + w, 25, COAL);
        for x in (18 - w..15 + w).step_by(3) {
            self.rect(x, 16, x + 1, 24, BEAM);
            self.line(x, 16, x, 23, WOOD);
        }
        for y in top..=17 {
            let r = (y - top) * (w - 2) / (17 - top) + 2;
            let center = 16 + (mid - 16) * (17 - y) / (17 - top);
            self.line(center - r, y, center + r, y, black);
            self.line(center - r + 1, y, center - 1, y, ruby);
            self.line(center - r + 1, y, center - r / 2, y, red);
            self.dot(center - r, y, ochre);
            self.dot(center, y, if y % 3 == 0 { CHALK } else { INK });
        }
        if v > 0 {
            self.flue(v, STONE);
        }
        if v == 0 || v == 2 {
            self.line(mid, 1, mid, 10, INK);
            self.rect(mid + 1, 2, mid + 6, 5, ruby);
            self.line(mid + 1, 2, mid + 6, 2, ochre);
            self.line(mid + 2, 3, mid + 4, 5, PEARL);
            self.dot(mid + 6, 5, INK);
        }
        if v == 3 {
            for x in (8..24).step_by(4) {
                self.line(x, 13, x + 2, 15, HONEY);
                self.line(x + 2, 15, x + 4, 13, CHALK);
            }
            self.line(8, 8, 8, 17, INK);
            self.rect(4, 8, 7, 12, ruby);
            self.dot(5, 10, PEARL);
        }
        self.rect(16 - w, 16, 16 + w, 18, INK);
        self.line(16 - w, 16, 16 + w, 16, STONE);
        for x in (17 - w..16 + w).step_by(4) {
            self.dot(x, 17, CHALK);
        }
        for d in [-1, 1] {
            let a = 16 + d * (w - 3);
            self.line(a, 15, a + d * 4, 9, INK);
            for k in 0..3 {
                self.line(
                    a - k * d,
                    15,
                    a + d * 4,
                    8 + k,
                    if k == 0 { PEARL } else { CHALK },
                );
            }
            self.dot(a + 4 * d, 7, LIGHT);
            let x = 16 + 6 * d;
            self.line(x, 25, 16 + 3 * d, 17, INK);
            self.line(x + d, 25, 16 + 3 * d, 17, CHALK);
            self.line(x, 24, 16 + 3 * d, 17, PEARL);
            for i in 0..(if v == 0 || v == 3 { 3 } else { 2 }) {
                let px = 16 + d * (7 + i * 3);
                let y = 18 + (i + v as i32) % 3;
                self.rect(px - 1, y, px + 1, 26, DARK);
                self.line(px, y - 2, px, 24, WOOD);
                self.dot(px, y - 2, PEARL);
                self.dot(px, 23, STONE);
            }
        }
        self.rect(13, 19, 19, 25, INK);
        self.rect(14, 20, 18, 25, 0x711e2d);
        self.line(15, 21, 15, 25, FLAME);
        self.line(16, 23, 16, 25, HONEY);
        self.line(17, 21, 17, 25, red);
        self.line(11, 26, 21, 26, SLATE);
        self.line(14, 15, 18, 15, PEARL);
        self.rect(15, 14, 17, 17, CHALK);
        self.dot(15, 15, COAL);
        self.dot(17, 15, COAL);
        self.dot(16, 17, INK);
    }

    fn spore_cap(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let [dark, shade, mid, tip] = ROOFS[4];
        self.oval(x, y, w, h, dark);
        self.oval(x - 1, y - 1, w - 1, h - 1, shade);
        self.oval(x - 2, y - 2, w - 3, (h - 2).max(1), mid);
        for i in -w + 1..w {
            self.dot(
                x + i,
                y + 1 + i.abs() / 4,
                if i % 3 == 0 { HONEY } else { tip },
            );
        }
        for (dx, dy) in [(-w / 2, -1), (1, -h / 2), (w / 2, 0)] {
            self.oval(x + dx, y + dy, 1, 1, CREAM);
            self.dot(x + dx, y + dy - 1, LIGHT);
        }
    }

    // Lantern Kin. Ribbed mushroom dwellings glow from the gills.
    fn lantern_nest(&mut self, v: usize) {
        let w = [12, 9, 8, 10][v];
        let y = [10, 14, 8, 12][v];
        let x = if v == 3 { 13 } else { 16 };
        for t in y..26i32 {
            let a = 5 + (t - 18).abs() / 3;
            self.line(x - a, t, x + a, t, DARK);
            self.line(x - a + 1, t, x + a - 1, t, 0xba779d);
            self.line(x - a + 1, t, x, t, 0xf6c7a6);
        }
        self.oval(x, 25, 9, 2, 0x5e4467);
        self.doorway(4, x, 19);
        self.oval(x - 3, 17, 1, 2, HONEY);
        self.oval(x + 3, 17, 1, 2, HONEY);
        self.spore_cap(x, y, w, if v == 0 { 8 } else { 5 });
        for d in [-1, 1] {
            let px = if v == 3 && d > 0 { 25 } else { x + 8 * d };
            self.line(px, 26, px, 19, PEARL);
            self.oval(px, 22, 1, 2, HONEY);
            if v == 0 || d == 1 {
                self.spore_cap(px, 18, 5, 3);
            }
        }
    }
}
