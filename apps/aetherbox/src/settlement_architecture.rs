// SPDX-License-Identifier: Apache-2.0
//! Original isometric miniature masonry and architecture. The tier is supplied
//! by the caller from real settlement state; this module changes no world data.
use crate::civilizations::Culture;
use eidolith_prometheus::png::ImageRgba;

pub const CONTENT: usize = 28;
pub const GUTTER: usize = 2;
pub const PIVOT: [f32; 2] = [14., 25.];
pub const FIRST_SLOT: usize = 208;
pub const ANNEX_FIRST_SLOT: usize = FIRST_SLOT + 15;
const COLUMNS: usize = 16;
const CELL: usize = CONTENT + 2 * GUTTER;

pub const CULTURES: [Culture; 6] = Culture::PEOPLES;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum Tier {
    Hut,
    Hall,
    Fort,
}
impl Tier {
    pub const ALL: [Self; 3] = [Self::Hut, Self::Hall, Self::Fort];
}

pub const fn slot(culture: Culture, tier: Tier) -> usize {
    // The original five annexes already occupy slots 223 through 227.
    if matches!(culture, Culture::Rivetkin) {
        229 + tier as usize
    } else {
        FIRST_SLOT + culture as usize * 3 + tier as usize
    }
}
pub const fn rect(culture: Culture, tier: Tier) -> [usize; 4] {
    let i = slot(culture, tier);
    [
        i % COLUMNS * CELL + GUTTER,
        i / COLUMNS * CELL + GUTTER,
        CONTENT,
        CONTENT,
    ]
}

pub const fn annex_rect(culture: Culture) -> [usize; 4] {
    let i = ANNEX_FIRST_SLOT + culture as usize;
    [
        i % COLUMNS * CELL + GUTTER,
        i / COLUMNS * CELL + GUTTER,
        CONTENT,
        CONTENT,
    ]
}

type Color = [u8; 3];
type Pt = [i32; 2];

struct Paint(ImageRgba);
impl Paint {
    fn dot(&mut self, x: i32, y: i32, c: Color, a: u8) {
        if !(2..=25).contains(&x) || !(2..=25).contains(&y) {
            return;
        }
        // A two-step integer pigment texture preserves silhouette and exact
        // byte stability, with no generated file or dependence on platform FP.
        let d = ((x.wrapping_mul(29) ^ y.wrapping_mul(61)) & 7) - 3;
        let [r, g, b] = c.map(|v| (i32::from(v) + d).clamp(0, 255) as u8);
        self.0.set(x as usize, y as usize, [r, g, b, a]);
    }
    fn poly(&mut self, ps: &[Pt], color: Color) {
        let min_x = ps.iter().map(|p| p[0]).min().unwrap_or(0).max(2);
        let max_x = ps.iter().map(|p| p[0]).max().unwrap_or(0).min(25);
        let min_y = ps.iter().map(|p| p[1]).min().unwrap_or(0).max(2);
        let max_y = ps.iter().map(|p| p[1]).max().unwrap_or(0).min(25);
        for y in min_y..=max_y {
            let v = 2 * y + 1;
            for x in min_x..=max_x {
                let u = 2 * x + 1;
                let mut inside = false;
                for i in 0..ps.len() {
                    let [a, b] = ps[i].map(|k| 2 * k);
                    let [c, d] = ps[(i + 1) % ps.len()].map(|k| 2 * k);
                    if (b > v) != (d > v) {
                        let dx = (u - a) * (d - b);
                        let side = (c - a) * (v - b);
                        if if d > b { dx < side } else { dx > side } {
                            inside = !inside;
                        }
                    }
                }
                if inside {
                    self.dot(x, y, color, 255);
                }
            }
        }
    }
    fn box_fill(&mut self, l: i32, t: i32, w: i32, h: i32, c: Color) {
        for y in t..t + h {
            for x in l..l + w {
                self.dot(x, y, c, 255);
            }
        }
    }
    fn stroke(&mut self, a: Pt, b: Pt, c: Color) {
        let step = (a[0] - b[0]).abs().max((a[1] - b[1]).abs()).max(1);
        for tick in 0..=step {
            self.dot(
                a[0] + (b[0] - a[0]) * tick / step,
                a[1] + (b[1] - a[1]) * tick / step,
                c,
                255,
            );
        }
    }
    fn ellipse(&mut self, x: i32, y: i32, rx: i32, ry: i32, c: Color, a: u8) {
        for yy in -ry..=ry {
            for xx in -rx..=rx {
                if xx * xx * ry * ry + yy * yy * rx * rx <= rx * rx * ry * ry {
                    self.dot(x + xx, y + yy, c, a);
                }
            }
        }
    }
    fn door(&mut self, x: i32, y: i32, w: i32, h: i32, trim: Color, dark: Color) {
        self.box_fill(x - 1, y - h + 1, w + 2, h, trim);
        self.box_fill(x, y - h + 2, w, h - 1, dark);
        self.stroke([x, y - h + 1], [x + w - 1, y - h + 1], trim);
    }
    fn house(&mut self, l: i32, r: i32, wall: i32, ground: i32, roof: i32, colors: [Color; 5]) {
        let [front, side, bright, dark, ridge] = colors;
        let m = (l + r) / 2;
        self.poly(
            &[
                [r, wall],
                [r + 3, wall - 2],
                [r + 3, ground - 3],
                [r, ground],
            ],
            side,
        );
        self.box_fill(l, wall, r - l, ground - wall, front);
        self.poly(
            &[
                [l - 1, wall],
                [m, wall - roof],
                [m + 3, wall - roof - 2],
                [r + 4, wall - 2],
                [r + 1, wall],
            ],
            dark,
        );
        self.poly(&[[l - 1, wall], [m, wall - roof], [r + 1, wall]], bright);
        self.stroke([l, wall - 1], [m, wall - roof], ridge);
        self.stroke([l + 1, ground - 2], [r - 1, ground - 2], side);
    }
}

const BLACK: Color = [22, 27, 32];

/// Synthesize the original 28px content. The same front floor anchor y=25
/// is shared across all cultures and tiers; no shadow touches the frame guard.
pub fn bake(culture: Culture, tier: Tier) -> ImageRgba {
    let mut p = Paint(ImageRgba::new(CONTENT, CONTENT, [0; 4]));
    let n = tier as i32;
    p.ellipse(14, 23, 8 + n * 2, 2, [20, 25, 30], 78);
    match culture {
        Culture::Dawnfolk => {
            // Oak beams below an asymmetrical clay roof, later a chimneystack
            // and a walled market compound with its own watch shelter.
            let color = [
                [164, 140, 97],
                [105, 93, 72],
                [151, 70, 46],
                [92, 49, 40],
                [220, 117, 66],
            ];
            if n > 0 {
                p.house(14, 22, 15, 22, 4, color);
                p.box_fill(18, 6 - n, 2, 7, [107, 82, 68]);
                p.box_fill(17, 6 - n, 4, 1, [193, 153, 110]);
            }
            p.house(7 - n * 2, 18 + n, 15 - n, 24, 5 + n, color);
            p.door(12, 23, 3 + n, 5, [124, 90, 58], BLACK);
            if n > 0 {
                p.box_fill(8 - n, 18, 2, 2, [236, 185, 100]);
            }
            if n == 2 {
                p.house(16, 22, 11, 20, 4, color);
                p.stroke([4, 19], [4, 23], [180, 156, 113]);
                p.stroke([5, 20], [22, 20], [190, 158, 106]);
                p.stroke([19, 21], [24, 18], [114, 96, 67]);
                p.box_fill(5, 21, 2, 3, [113, 80, 54]);
                p.box_fill(21, 19, 2, 4, [113, 80, 54]);
                p.door(12, 23, 4, 4, [177, 142, 90], BLACK);
            }
        }
        Culture::Stonekin => {
            // Slate terraces with flat-carved lintels; large halls and actual
            // fort tier use layered buttresses and angular crenellations.
            let (l, r, y) = (8 - 2 * n, 19 + 2 * n, 15 - 3 * n);
            p.poly(
                &[[l, y], [r, y], [r + 3, y - 3], [l + 3, y - 3]],
                [137, 163, 165],
            );
            p.poly(
                &[[r, y], [r + 3, y - 3], [r + 3, 21], [r, 24]],
                [56, 77, 90],
            );
            p.box_fill(l, y, r - l, 24 - y, [105, 130, 138]);
            for sy in (y + 3..23).step_by(3) {
                p.stroke([l + 1, sy], [r - 2, sy], [81, 104, 118]);
            }
            p.door(12, 23, 3 + n, 5 + n, [164, 170, 153], BLACK);
            p.box_fill(6 - n, 22, 14 + 2 * n, 2, [74, 96, 95]);
            if n > 0 {
                p.box_fill(l - 1, y + 1, 3, 21 - y, [128, 149, 145]);
                p.box_fill(r - 2, y + 1, 2, 21 - y, [115, 139, 144]);
                p.box_fill(13, y + 2, 2, 2, [100, 213, 200]);
            }
            if n == 2 {
                for x in (l..r).step_by(4) {
                    p.box_fill(x, y - 3, 3, 4, [163, 178, 175]);
                }
                p.box_fill(12, 18, 5, 5, BLACK);
            }
        }
        Culture::Verdant => {
            // Raised living-wood decks and an organic crown rather than
            // masonry. Taller tiers add more supports, canopy tiers and stairs.
            let trunk = [109, 86, 65];
            for i in 0..=n {
                let x = 9 + i * 4;
                p.stroke([x, 23], [x + 1, 12 - n], trunk);
                p.stroke([x + 1, 23], [x + 2, 12 - n], [145, 109, 70]);
            }
            p.poly(
                &[[6 - n, 17], [19 + n, 17], [23, 14], [9, 14]],
                [135, 104, 67],
            );
            p.poly(
                &[[6 - n, 17], [19 + n, 17], [21 + n, 19], [6 - n, 19]],
                [77, 58, 47],
            );
            p.poly(
                &[[9, 16], [11, 11 - n], [17 + n, 11 - n], [21, 16]],
                [50, 80, 63],
            );
            p.ellipse(13, 11 - n, 6 + n, 4 + n, [65, 112, 61], 255);
            p.ellipse(11, 10 - n, 4 + n, 3 + n, [107, 152, 74], 255);
            p.ellipse(16, 12 - n, 4 + n, 2 + n, [66, 113, 57], 255);
            p.stroke([8, 10 - n], [11, 8 - n], [160, 182, 86]);
            p.door(13, 16, 2 + n, 4, [117, 93, 67], BLACK);
            p.stroke([7, 19], [4, 24], [139, 103, 64]);
            p.stroke([9, 19], [6, 24], [153, 117, 76]);
            for y in 20..24 {
                p.dot(6 + (23 - y) / 2, y, [170, 123, 75], 255);
            }
            if n > 0 {
                p.ellipse(21, 12, 3 + n, 3, [68, 112, 68], 255);
                p.stroke([21, 20], [22, 13], [103, 85, 63]);
                p.dot(9, 16, [222, 192, 95], 255);
            }
            if n == 2 {
                p.ellipse(16, 5, 4, 3, [121, 156, 78], 255);
                p.stroke([16, 9], [16, 5], [146, 108, 65]);
                p.stroke([5, 16], [22, 14], [192, 143, 85]);
                p.ellipse(6, 14, 4, 2, [57, 97, 64], 255);
            }
        }
        Culture::Emberborn => {
            // Obsidian fins, copper hardware, muted fired-glass light. The
            // red panels are materials and windows, not authoritative fire.
            let (l, r, roof) = (8 - 2 * n, 20 + 2 * n, 8 - 2 * n);
            p.poly(
                &[
                    [l, 24],
                    [l + 1, 15 - n],
                    [13, roof],
                    [18, roof + 2],
                    [r, 15 - n],
                    [r, 23],
                ],
                [67, 52, 61],
            );
            p.poly(
                &[[l + 1, 15 - n], [13, roof], [14, 15], [12, 24], [l, 24]],
                [111, 76, 67],
            );
            p.poly(
                &[[14, 15], [18, roof + 2], [r, 15 - n], [r - 1, 23], [15, 24]],
                [47, 42, 56],
            );
            p.stroke([l + 1, 15 - n], [13, roof], [192, 106, 69]);
            p.door(13, 23, 3 + n, 6, [132, 71, 53], BLACK);
            p.stroke([13, 13 - n], [17, 14 - n], [237, 141, 72]);
            if n > 0 {
                p.poly(
                    &[[22, 13], [23, 8 - n], [25, 12], [25, 21], [22, 22]],
                    [102, 64, 62],
                );
                p.stroke([23, 12], [23, 16], [228, 119, 67]);
                p.stroke([5, 20], [22, 20], [151, 89, 69]);
            }
            if n == 2 {
                p.poly(&[[3, 23], [4, 10], [6, 6], [9, 12], [9, 23]], [110, 71, 68]);
                p.stroke([5, 11], [5, 19], [221, 121, 63]);
                p.stroke([4, 23], [23, 23], [84, 56, 54]);
            }
        }
        Culture::Rivetkin => {
            let teal = [23, 138, 133];
            let brass = [240, 170, 82];
            let shadow = [62, 61, 67];
            p.box_fill(7 - n * 2, 13 - n, 14 + n * 4, 11 + n, [146, 83, 53]);
            p.box_fill(9, 15 - n, 9, 9 + n, [189, 115, 61]);
            for x in [7 - n * 2, 19 + n * 2] {
                p.box_fill(x, 6 - n, 3, 17 + n, shadow);
                p.box_fill(x, 5 - n, 3, 3, brass);
                p.stroke([x, 11 - n], [x + 2, 11 - n], teal);
            }
            p.ellipse(14, 13 - n, 8 + n * 2, 5 + n, teal, 255);
            p.stroke([6 - n, 14 - n], [22 + n, 14 - n], brass);
            p.ellipse(14, 10 - n, 3 + n, 3 + n, shadow, 255);
            p.ellipse(14, 10 - n, 2 + n, 2 + n, brass, 255);
            p.ellipse(14, 10 - n, 1 + n, 1 + n, [48, 95, 96], 255);
            p.door(12, 23, 4, 6, [245, 192, 96], BLACK);
            if n > 0 {
                p.box_fill(4, 16, 5, 8, teal);
                p.box_fill(5, 17, 3, 3, brass);
            }
            if n == 2 {
                p.box_fill(6, 4, 15, 3, shadow);
                for x in [6, 10, 14, 18] {
                    p.box_fill(x, 2, 3, 3, brass);
                }
            }
        }
        Culture::Mycelial => {
            // Fungal living halls, with broad overlapping caps and low
            // bioluminescent-warm porches instead of gabled building shells.
            if n > 0 {
                p.box_fill(20, 13, 3, 9, [112, 87, 108]);
                p.ellipse(21, 12, 4, 3, [111, 69, 122], 255);
                p.stroke([18, 12], [23, 11], [180, 117, 176]);
            }
            p.poly(
                &[[9 - n, 24], [10, 14 - n], [19, 14 - n], [20 + n, 24]],
                [113, 91, 119],
            );
            p.poly(
                &[[10, 24], [11, 14 - n], [15, 14 - n], [14, 24]],
                [154, 126, 147],
            );
            p.ellipse(14, 14 - n, 8 + n, 3, [84, 60, 107], 255);
            p.ellipse(14, 12 - n, 8 + n, 5 + n, [137, 77, 132], 255);
            p.ellipse(12, 10 - n, 5 + n, 3 + n, [186, 112, 168], 255);
            p.stroke([7 - n, 13 - n], [20 + n, 13 - n], [218, 138, 188]);
            p.door(13, 23, 3 + n, 6, [190, 130, 143], BLACK);
            p.dot(11, 18, [169, 229, 219], 255);
            p.dot(17 + n, 18, [205, 230, 176], 255);
            if n > 0 {
                p.dot(11, 8 - n, [241, 173, 200], 255);
                p.dot(15, 9 - n, [225, 159, 189], 255);
                p.stroke([18, 20], [23, 18], [183, 136, 123]);
            }
            if n == 2 {
                p.box_fill(6, 15, 3, 8, [141, 106, 126]);
                p.ellipse(6, 14, 3, 3, [156, 80, 133], 255);
                p.ellipse(17, 5, 4, 3, [180, 105, 175], 255);
                p.stroke([6, 21], [18, 21], [232, 165, 168]);
            }
        }
    }
    p.0
}

/// Small original homesteads. The renderer treats these as campus
/// silhouettes for the native aggregate house count, not addressable buildings.
pub fn bake_annex(culture: Culture) -> ImageRgba {
    let mut p = Paint(ImageRgba::new(CONTENT, CONTENT, [0; 4]));
    p.ellipse(14, 23, 10, 2, [20, 25, 30], 78);
    match culture {
        Culture::Dawnfolk => {
            // Long, thatched croft and an exposed wooden porch.
            p.house(
                4,
                21,
                15,
                24,
                6,
                [
                    [177, 148, 101],
                    [99, 78, 58],
                    [177, 99, 44],
                    [105, 58, 33],
                    [237, 170, 79],
                ],
            );
            p.stroke([6, 15], [14, 10], [222, 143, 66]);
            p.stroke([11, 16], [16, 12], [222, 143, 66]);
            p.box_fill(11, 19, 14, 2, [123, 85, 49]);
            p.box_fill(24, 19, 1, 5, [119, 79, 48]);
            p.door(15, 23, 3, 5, [173, 123, 72], BLACK);
        }
        Culture::Stonekin => {
            // Low stepped slate lodge, inset doorway and two miner's lamps.
            p.poly(
                &[
                    [3, 23],
                    [3, 18],
                    [7, 14],
                    [9, 11],
                    [17, 11],
                    [23, 15],
                    [25, 20],
                    [24, 24],
                ],
                [78, 97, 104],
            );
            p.poly(
                &[[4, 18], [9, 14], [18, 14], [21, 16], [21, 19], [4, 20]],
                [139, 156, 153],
            );
            p.poly(&[[8, 14], [11, 10], [17, 10], [17, 14]], [182, 194, 170]);
            p.box_fill(10, 17, 10, 6, [100, 121, 130]);
            p.door(13, 23, 3, 5, [172, 183, 164], BLACK);
            p.dot(9, 20, [131, 207, 174], 255);
            p.dot(19, 20, [131, 207, 174], 255);
        }
        Culture::Verdant => {
            // A little upright living bough with a hanging woven home.
            p.stroke([7, 24], [8, 6], [138, 105, 65]);
            p.stroke([8, 23], [9, 7], [110, 79, 50]);
            p.ellipse(8, 8, 5, 4, [86, 136, 70], 255);
            p.ellipse(6, 6, 3, 2, [159, 182, 89], 255);
            p.ellipse(10, 9, 4, 2, [63, 110, 64], 255);
            p.stroke([9, 11], [19, 13], [167, 132, 72]);
            p.poly(
                &[[13, 14], [19, 10], [24, 15], [22, 20], [14, 20], [11, 17]],
                [112, 151, 81],
            );
            p.stroke([14, 18], [23, 17], [167, 145, 85]);
            p.stroke([16, 20], [20, 23], [173, 121, 68]);
            p.door(17, 20, 2, 4, [184, 136, 80], BLACK);
        }
        Culture::Emberborn => {
            // Kiln-shaped shelter; copper ribs and framed fired-glass windows.
            p.poly(
                &[[4, 23], [6, 16], [12, 13], [17, 14], [20, 18], [23, 23]],
                [115, 73, 60],
            );
            p.poly(
                &[
                    [12, 13],
                    [16, 12],
                    [20, 14],
                    [22, 19],
                    [23, 23],
                    [18, 21],
                    [17, 17],
                ],
                [56, 45, 52],
            );
            p.box_fill(17, 8, 4, 7, [90, 66, 59]);
            p.box_fill(16, 7, 6, 2, [165, 106, 69]);
            p.stroke([5, 22], [12, 15], [203, 123, 66]);
            p.stroke([8, 22], [15, 16], [197, 105, 60]);
            p.door(11, 23, 3, 5, [164, 86, 52], BLACK);
            p.box_fill(18, 19, 2, 2, [239, 156, 79]);
        }
        Culture::Rivetkin => {
            p.box_fill(5, 17, 18, 7, [119, 78, 57]);
            p.box_fill(18, 6, 4, 16, [67, 60, 69]);
            p.box_fill(17, 6, 6, 2, [240, 165, 73]);
            p.ellipse(12, 16, 9, 5, [18, 143, 138], 255);
            p.stroke([4, 17], [20, 17], [238, 181, 93]);
            p.ellipse(12, 15, 3, 3, [243, 169, 90], 255);
            p.ellipse(12, 15, 1, 1, [54, 62, 72], 255);
            p.door(10, 23, 4, 4, [240, 160, 99], BLACK);
        }
        Culture::Mycelial => {
            // Paired asymmetric cap pods rather than a recolored timber roof.
            p.box_fill(8, 15, 6, 8, [155, 119, 141]);
            p.box_fill(17, 13, 4, 10, [128, 92, 123]);
            p.ellipse(10, 13, 7, 4, [145, 79, 137], 255);
            p.ellipse(8, 12, 4, 2, [204, 125, 174], 255);
            p.ellipse(20, 11, 5, 4, [104, 67, 123], 255);
            p.ellipse(19, 10, 3, 2, [170, 109, 166], 255);
            p.stroke([4, 15], [15, 15], [231, 156, 193]);
            p.stroke([17, 13], [24, 13], [186, 136, 174]);
            p.door(9, 23, 3, 5, [215, 141, 166], BLACK);
            p.dot(20, 17, [167, 217, 180], 255);
        }
    }
    p.0
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mask(img: &ImageRgba) -> Vec<bool> {
        img.data.chunks_exact(4).map(|a| a[3] == 255).collect()
    }
    #[test]
    fn widths_and_atlas_slots_keep_earlier_species_and_floor_anchor_fixed() {
        for (i, c) in CULTURES.into_iter().enumerate() {
            for t in Tier::ALL {
                let k = slot(c, t);
                assert_eq!(k, if i == 5 { 229 } else { 208 + i * 3 } + t as usize);
                let [x, y, w, h] = rect(c, t);
                assert_eq!([w, h], [28, 28]);
                assert!(x > 0 && y > 0 && x + w + 2 <= 512 && y + h + 2 <= 512);
                let img = bake(c, t);
                assert_eq!(img, bake(c, t));
                assert_eq!((img.width, img.height), (28, 28));
                assert!(img.data.chunks_exact(4).any(|p| p[3] == 78));
                let has_floor = (0..28).any(|x| img.get(x, 23)[3] == 255);
                assert!(has_floor, "missing floor at {c:?}/{t:?}");
                for u in 0..28 {
                    assert_eq!(img.get(u, 0)[3] + img.get(u, 27)[3], 0);
                    assert_eq!(img.get(0, u)[3] + img.get(27, u)[3], 0);
                }
            }
        }
        assert_eq!(PIVOT, [14., 25.]);
    }

    #[test]
    fn campus_annexes_are_deterministic_original_geometry_with_guarded_slots() {
        let mut seen = Vec::<Vec<bool>>::new();
        for (i, c) in CULTURES.into_iter().enumerate() {
            let [x, y, w, h] = annex_rect(c);
            assert_eq!((y / CELL) * COLUMNS + x / CELL, ANNEX_FIRST_SLOT + i);
            assert!(x + w + GUTTER <= 512 && y + h + GUTTER <= 512);
            let img = bake_annex(c);
            assert_eq!(img, bake_annex(c));
            let m = mask(&img);
            assert!(m.iter().filter(|&&a| a).count() >= 50);
            assert!(
                m.iter()
                    .zip(mask(&bake(c, Tier::Hut)))
                    .filter(|(a, b)| **a != *b)
                    .count()
                    > 24
            );
            assert!(seen
                .iter()
                .all(|p| m.iter().zip(p).filter(|(a, b)| a != b).count() > 24));
            for u in 0..28 {
                assert_eq!(img.get(u, 0)[3] + img.get(u, 27)[3], 0);
                assert_eq!(img.get(0, u)[3] + img.get(27, u)[3], 0);
            }
            seen.push(m);
        }
    }

    #[test]
    fn all_tiers_and_cultures_use_distinct_geometry_not_recolors() {
        let mut seen = Vec::<Vec<bool>>::new();
        for c in CULTURES {
            let mut coverage = 0;
            for t in Tier::ALL {
                let m = mask(&bake(c, t));
                let filled = m.iter().filter(|&&a| a).count();
                assert!(
                    filled > coverage + 22,
                    "weak tier expansion {c:?}/{t:?} {coverage} -> {filled}"
                );
                coverage = filled;
                for prior in &seen {
                    assert!(
                        m.iter().zip(prior).filter(|(a, b)| a != b).count() > 24,
                        "copied alpha profile in {c:?}/{t:?}"
                    );
                }
                seen.push(m);
            }
        }
    }
}
