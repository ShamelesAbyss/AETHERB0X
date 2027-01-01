// SPDX-License-Identifier: Apache-2.0
//! Original 32-pixel silhouettes baked once in the shared, guttered studio sheet.
//! One sun direction for roofs, stone, leaves, ships and people. No frame-time
//! rasterization, draw-time randomness or additional texture bindings.
use crate::studio::{StudioFrame as F, INNER};
use eidolith_prometheus::png::ImageRgba;

type Color = u32;
const INK: Color = 0x252037;
const DARK: Color = 0x493043;
const BEAM: Color = 0x884533;
const WOOD: Color = 0xcb7850;
const HONEY: Color = 0xf1ab56;
const CREAM: Color = 0xffe6ab;
const LIGHT: Color = 0xfff6cd;
const STONE: Color = 0x807884;
const SHALE: Color = 0x4c5066;
const HAIR: Color = 0x462437;

// Culture order is Dawnfolk, Stonekin, Verdant, Emberborn and Lantern Kin.
const ROOFS: [[Color; 4]; 5] = [
    [0x7e343a, 0xc95334, 0xf48339, 0xffcf6d],
    [0x343451, 0x375184, 0x5588b2, 0x9fe2e4],
    [0x143d48, 0x127063, 0x37ab73, 0xb7e67a],
    [0x5e203f, 0xac2648, 0xe84b50, 0xff9964],
    [0x462358, 0x793981, 0xb169bd, 0xffb2be],
];
struct Pen(ImageRgba);
impl Pen {
    fn dot(&mut self, x: i32, y: i32, c: Color) {
        if (0..32).contains(&x) && (0..32).contains(&y) {
            self.0.set(
                x as usize,
                y as usize,
                [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255],
            );
        }
    }
    fn rect(&mut self, l: i32, t: i32, r: i32, b: i32, c: Color) {
        for y in t..=b {
            for x in l..=r {
                self.dot(x, y, c)
            }
        }
    }
    fn line(&mut self, x: i32, y: i32, u: i32, v: i32, c: Color) {
        let n = (u - x).abs().max((v - y).abs()).max(1);
        for i in 0..=n {
            self.dot(
                (x * (n - i) + u * i + n / 2) / n,
                (y * (n - i) + v * i + n / 2) / n,
                c,
            )
        }
    }
    fn oval(&mut self, x: i32, y: i32, w: i32, h: i32, c: Color) {
        for j in -h..=h {
            for i in -w..=w {
                if i * i * h * h + j * j * w * w <= w * w * h * h {
                    self.dot(x + i, y + j, c);
                }
            }
        }
    }
    fn pane(&mut self, x: i32, y: i32) {
        self.rect(x - 1, y - 1, x + 2, y + 3, DARK);
        self.rect(x, y, x + 1, y + 2, 0xff972d);
        self.rect(x, y, x, y + 1, LIGHT);
        self.line(x - 1, y + 3, x + 2, y + 3, WOOD);
    }
    fn post(&mut self, x: i32, t: i32, b: i32) {
        self.rect(x, t, x + 1, b, DARK);
        self.line(x, t, x, b, WOOD);
    }
    // A tiled hip roof with a ridge thrown back from the viewer. The eaves,
    // steps, chimney and gable profiles are specific to the five cultures.
    fn roof(&mut self, culture: usize, y: i32, w: i32, h: i32) {
        let [under, shade, sun, edge] = ROOFS[culture];
        for row in 0..=h {
            let lobe = match culture {
                0 => w * (row + h) / (2 * h),
                1 => (3 * w * (row + h) / (4 * h)).min(w),
                2 => 1 + (w - 1) * row * row / (h * h),
                3 => (w - 2) * (row + h) / (2 * h) + 2 * i32::from(row == h),
                _ => (1..=w)
                    .rev()
                    .find(|r| r * r * h * h + (h - row) * (h - row) * w * w <= w * w * h * h)
                    .unwrap_or(1),
            };
            let mid = 16 + (h - row) / 3;
            let ridge = mid - lobe / 3;
            for x in mid - lobe..=mid + lobe {
                let stripe = (x + row / 3 * 2).rem_euclid(5);
                let paint = if row == h || x == mid + lobe {
                    under
                } else if row == 0 || x == mid - lobe || (x == ridge && row % 3 != 2) {
                    edge
                } else if x > ridge {
                    if row % 3 == 2 && stripe != 0 {
                        under
                    } else {
                        shade
                    }
                } else if (row % 3 == 2 && stripe != 0) || (stripe == 0 && row % 3 != 2) {
                    shade
                } else {
                    sun
                };
                self.dot(x, y + row, paint);
            }
        }
        self.line(16 - w, y + h + 1, 16 + w, y + h + 1, INK);
        self.line(16 - w, y + h - 1, 16 - w / 3, y + h - 1, edge);
        if culture == 3 {
            for d in [-1, 1] {
                self.line(16 + d * w, y + h, 16 + d * (w + 1), y + h - 3, HONEY);
            }
        }
        if culture == 4 {
            for (dx, dy) in [(-5, 4), (2, 2), (6, 5), (-2, 6)] {
                self.oval(16 + dx, y + dy, 1, 1, CREAM);
            }
        }
    }
    fn home(&mut self, c: usize, v: usize) {
        let [under, shade, sun, edge] = ROOFS[c];
        let w = [12, 10, 9, 11][v];
        let top = [13, 17, 12, 16][v];
        let l = 16 - w;
        let r = 16 + w;
        self.rect(l - 1, 23, r + 1, 26, INK);
        self.rect(l, 23, r, 25, SHALE);
        for i in (l..r).step_by(4) {
            self.line(i, 25, i + 2, 25, STONE)
        }
        self.rect(l, top, r, 24, DARK);
        self.rect(l + 1, top + 1, 19, 23, 0xf7cb87);
        self.rect(20, top + 1, r - 1, 23, 0xb46f50);
        for x in [l, 18, r - 1] {
            self.post(x, top, 24);
        }
        self.rect(l + 1, top, 18, top + 2, WOOD);
        self.rect(20, top, r, top + 2, BEAM);
        self.line(l + 2, top + 3, l + 5, top + 5, BEAM);
        self.line(17, top + 3, 14, top + 6, BEAM);
        self.rect(12, 20, 16, 25, INK);
        self.rect(13, 19, 15, 25, DARK);
        self.rect(13, 20, 15, 24, BEAM);
        self.line(13, 20, 13, 24, WOOD);
        self.dot(15, 22, LIGHT);
        self.line(11, 26, 17, 26, CREAM);
        self.pane(l + 3, 20);
        self.pane(21, 20);
        if v == 2 || v == 0 {
            self.rect(l - 1, 17, r + 1, 18, DARK);
            self.line(l - 1, 17, 18, 17, WOOD);
            self.pane(11, 14);
            self.pane(15, 14);
        }
        if c != 2 && c != 4 {
            self.rect(r - 4, top - 8, r - 1, top, DARK);
            self.line(r - 3, top - 8, r - 3, top, WOOD);
            self.rect(r - 5, top - 9, r, top - 8, BEAM);
            self.line(r - 5, top - 9, r, top - 9, HONEY);
        }
        let roof_h = [7, 8, 7, 6][v];
        self.roof(c, top - roof_h, w + 1, roof_h);
        if v == 0 {
            self.rect(12, 6, 18, 11, DARK);
            self.rect(13, 6, 17, 11, CREAM);
            self.pane(15, 8);
            for i in 0..5 {
                self.line(15 - i, 2 + i, 15 + i, 2 + i, shade);
                self.dot(15 - i, 2 + i, edge)
            }
            self.line(10, 7, 20, 7, under);
            self.dot(15, 1, LIGHT);
        } else if v == 3 {
            self.line(10, 16, 18, 16, INK);
            for j in 0..3 {
                for i in 10 - j..=18 + j {
                    self.dot(i, 17 + j, if i / 2 % 2 == 0 { CREAM } else { sun });
                }
            }
            self.line(8, 20, 20, 20, under);
        } else if v == 1 {
            for x in 6..10 {
                self.dot(x, 25, 0x47804d);
            }
            self.dot(7, 24, 0xff7481);
        }
    }
    fn site(&mut self, k: F) {
        self.rect(4, 16, 27, 26, INK);
        self.rect(5, 16, 26, 24, STONE);
        self.rect(7, 18, 24, 22, BEAM);
        for x in (5..26).step_by(5) {
            self.line(x, 23, x + 3, 23, CREAM);
            self.line(x, 16, x + 3, 16, 0xd5b59e);
            self.dot(x, 24, SHALE);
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
                )
            }
            self.oval(23, 24, 4, 2, 0x335651);
            self.line(24, 21, 27, 16, 0x82a850);
            return;
        }
        if k == F::Citadel {
            self.rect(4, 12, 27, 23, SHALE);
            for y in [6, 10, 14, 18, 22] {
                for x in [5, 9, 19, 23] {
                    self.rect(x, y, x + 3, y + 2, STONE)
                }
            }
            for x in [4, 19] {
                self.rect(x, 5, x + 8, 24, SHALE);
                self.rect(x + 1, 5, x + 5, 22, 0xb7b6b0);
                self.rect(x - 1, 4, x + 9, 6, STONE);
                for i in [0, 4, 8] {
                    self.rect(x + i - 1, 2, x + i + 1, 4, 0xe1d5b8)
                }
                self.pane(x + 3, 10);
                self.pane(x + 3, 17);
            }
            self.rect(13, 17, 18, 25, INK);
            self.line(12, 16, 19, 16, HONEY);
            return;
        }
        if k != F::StonePad {
            for x in [6, 15, 23] {
                self.post(x, 10, 24);
            }
            for y in [11, 17] {
                self.rect(5, y, 25, y + 1, BEAM);
                self.line(5, y, 25, y, CREAM)
            }
            for x in [6, 15] {
                self.line(x, 22, x + 8, 12, WOOD);
            }
            for d in [-1, 1] {
                self.line(15, 4, 15 + 11 * d, 11, WOOD)
            }
            if k == F::RoofFrame {
                self.rect(8, 13, 22, 22, 0xce925f);
                self.rect(14, 17, 18, 23, DARK);
                self.pane(10, 16);
                self.roof(0, 5, 11, 8);
                self.line(21, 5, 26, 23, DARK);
            }
            for i in [0, 4] {
                self.line(22 + i, 24, 19 + i, 10, HONEY)
            }
            for y in (12..23).step_by(3) {
                let x = 19 + (y - 10) / 4;
                self.line(x, y, x + 4, y, CREAM);
            }
        }
        for y in [21, 23, 25] {
            self.line(3, y, 11, y, WOOD);
            self.dot(3, y, CREAM)
        }
    }

    fn person(&mut self, c: usize, step: bool) {
        let [dark, middle, bright, trim] = ROOFS[c];
        let skin = [0xf3b071, 0xcca07b, 0xffcf94, 0x9fbd63, 0xdfb3ff][c];
        let v = i32::from(step);
        let y = 8 + v + i32::from(c == 1);
        for d in [-1, 1] {
            let boot = 16 + d * (2 + v * 3);
            self.line(16 + 2 * d, 21, boot, 26, INK);
            self.line(15 + 2 * d, 21, boot - 1, 26, DARK);
            self.rect(boot - 2, 25, boot + 2, 26, INK);
            self.dot(boot - 1, 25, WOOD);
        }
        self.rect(11, y + 6, 20, 22, INK);
        self.rect(12, y + 7, 19, 21, dark);
        self.rect(13, y + 7, 17, 20, bright);
        self.line(13, 18, 19, 18, DARK);
        self.dot(16, 18, HONEY);
        self.line(11, 21, 20, 21, trim);
        for d in [-1, 1] {
            let hand = 16 + d * (6 - v * 3);
            let x = 16 + d * 4;
            self.line(x, 16, hand, 20, INK);
            self.rect(hand - 1, 19, hand + 1, 21, BEAM);
            self.line(hand - 1, 19, hand, 20, skin);
            self.rect(x - 1, 15, x + 1, 17, middle);
            self.line(x - 2, 15, x + 1, 15, trim);
        }
        self.oval(16, y, 6, 6, INK);
        self.rect(11, y - 3, 21, y + 4, HAIR);
        self.rect(13, y - 2, 21, y + 3, skin);
        self.line(13, y + 4, 20, y + 4, BEAM);
        self.rect(11, y - 3, 13, y + 1, HAIR);
        self.line(13, y + 5, 20, y + 5, trim);
        self.dot(21, y + 1, skin);
        self.line(16, y, 16, y + 1, INK);
        self.line(20, y, 20, y + 1, INK);
        self.dot(15, y + 2, 0xe97856);
        self.dot(18, y + 3, DARK);
        match c {
            0 => {
                self.rect(12, y - 5, 20, y - 3, HONEY);
                self.line(12, y - 5, 19, y - 5, LIGHT);
                self.line(9, y - 2, 23, y - 2, WOOD);
                self.line(9, y - 3, 23, y - 3, trim);
                self.line(12, y - 4, 20, y - 4, middle);
            }
            1 => {
                self.oval(16, y - 3, 6, 3, middle);
                self.rect(10, y - 3, 22, y - 2, trim);
                self.line(19, y - 5, 19, y - 1, LIGHT);
                self.oval(17, y + 5, 4, 2, HAIR);
                self.line(16, y + 5, 17, y + 6, WOOD);
            }
            2 => {
                self.line(13, y + 1, 8, y - 2, skin);
                self.oval(15, y - 4, 6, 2, bright);
                self.line(11, y - 4, 7, y - 6, trim);
                self.line(9, y - 2, 20, y - 4, trim);
            }
            3 => {
                self.rect(14, y - 6, 19, y - 4, middle);
                self.line(10, y - 2, 21, y - 2, bright);
                for x in [14, 20] {
                    self.line(x, y + 4, x, y + 2, LIGHT);
                }
            }
            _ => {
                self.oval(16, y - 3, 8, 4, middle);
                self.oval(14, y - 4, 5, 2, bright);
                self.line(9, y - 2, 23, y - 2, trim);
                self.dot(14, y - 5, LIGHT);
                self.dot(19, y - 4, LIGHT);
            }
        }
    }
    fn sail(&mut self) {
        self.rect(14, 3, 15, 23, DARK);
        self.line(15, 3, 25, 4, 0xd43a3e);
        self.line(15, 4, 20, 5, 0xff8a37);
        self.line(14, 5, 3, 20, BEAM);
        self.line(16, 5, 28, 20, BEAM);
        for i in 0..13 {
            let bend = (i * (13 - i)) / 13;
            self.line(
                16 + bend,
                6 + i,
                16 + i,
                6 + i,
                if i % 5 == 0 { 0xd88c49 } else { LIGHT },
            );
            self.line(13 - i * 2 / 3, 7 + i, 13, 7 + i, CREAM);
        }
        self.line(19, 12, 23, 12, 0xea6144);
        self.line(22, 10, 22, 16, 0xea6144);
        for i in 0..7 {
            self.line(
                2 + i,
                20 + i,
                29 - i,
                20 + i,
                [INK, HONEY, BEAM, WOOD, DARK, 0x246475, INK][i as usize],
            );
        }
        for i in [8, 12, 16, 20] {
            self.dot(i, 23, CREAM)
        }
        self.line(5, 27, 22, 27, 0x7ce5df);
        self.line(23, 26, 28, 26, LIGHT);
        self.line(12, 29, 17, 29, 0xa3f8fd);
    }
    fn wagon(&mut self, k: F) {
        self.rect(4, 16, 25, 22, DARK);
        self.rect(5, 17, 24, 20, WOOD);
        self.line(5, 18, 24, 18, CREAM);
        if k == F::TimberWagon {
            for (x, y) in [(5, 14), (10, 14), (7, 10)] {
                self.rect(x, y - 2, x + 14, y + 2, BEAM);
                self.line(x, y - 1, x + 13, y - 1, WOOD);
                self.oval(x, y, 2, 2, HONEY);
                self.dot(x, y, BEAM)
            }
        } else {
            for (x, y) in [(7, 13), (14, 13), (18, 12), (12, 10)] {
                self.oval(x, y, 4, 3, SHALE);
                self.oval(x - 1, y - 1, 3, 2, 0xb0afae);
                self.line(x - 2, y - 2, x, y - 2, LIGHT);
            }
        }
        for x in [9, 21] {
            self.oval(x, 23, 4, 4, INK);
            self.oval(x, 23, 3, 3, WOOD);
            self.oval(x, 23, 2, 2, DARK);
            self.dot(x, 23, CREAM);
        }
        self.post(24, 6, 20);
        self.rect(25, 6, 29, 9, 0xde414a);
        self.line(25, 6, 29, 6, HONEY);
    }
    fn field(&mut self, k: F) {
        self.rect(1, 6, 30, 29, DARK);
        self.rect(2, 6, 29, 27, BEAM);
        for row in 0..4 {
            let y = 10 + row * 5;
            self.line(2, y, 29, y, 0x623d31);
            self.line(2, y - 1, 29, y - 1, 0xc57c48);
            for x in (3..29).step_by(3) {
                let (h, stem, top) = match k {
                    F::Sprouts => (3, 0x55702f, 0xb0da4f),
                    F::Barley => (6, 0xb67522, 0xffda5a),
                    F::Wilt => (2, 0x914431, 0xcb9542),
                    _ => {
                        self.dot(x, y - 2, HONEY);
                        continue;
                    }
                };
                let h = h + (x + row) % 2;
                self.line(x, y, x - 1, y - h, stem);
                self.line(x, y - h + 2, x + 1, y - h, top);
                self.dot(x - 1, y - h, top);
                if k == F::Barley {
                    self.dot(x, y - h - 1, LIGHT)
                }
            }
        }
        for x in [3, 16, 27] {
            self.post(x, 23, 29)
        }
        self.line(3, 25, 28, 25, CREAM);
        self.line(3, 26, 28, 26, WOOD);
    }
    fn tree(&mut self, k: F) {
        let [base, dark, mid, lit, tip] = match k {
            F::Cedar => [0x103543, 0x135450, 0x1e8463, 0x65b568, 0xd3e896],
            F::Cherry => [0x6f3554, 0xb85272, 0xee7d8a, 0xffb9aa, 0xffe9c7],
            F::CopperBeech => [0x643744, 0xa64932, 0xd97928, 0xfdb33e, 0xffdd65],
            F::Osier => [0x174450, 0x266050, 0x5b9c61, 0x8fbd59, 0xf0db6f],
            F::Cypress => [0x103848, 0x144547, 0x197266, 0x4aa86f, 0x91cf72],
            _ => [0x1f493e, 0x29673c, 0x579547, 0x8fc447, 0xcce756],
        };
        self.rect(14, 14, 17, 26, DARK);
        self.line(15, 18, 15, 25, WOOD);
        self.line(10, 27, 15, 24, DARK);
        self.line(16, 24, 20, 26, DARK);
        self.line(14, 22, 8, 15, BEAM);
        self.line(17, 22, 21, 18, BEAM);
        if matches!(k, F::Cypress | F::Cedar) {
            for tier in (0i32..4).rev() {
                let w = if k == F::Cypress {
                    4 + tier / 2
                } else {
                    4 + tier * 2
                };
                for y in 0..9 {
                    let r = 1 + y * w / 9;
                    for x in -r..=r {
                        let j = 2 + tier * 4 + y + x.abs() % 2;
                        let shade = if y == 8 {
                            base
                        } else if x == -r || y == 0 {
                            tip
                        } else if x > 1 {
                            dark
                        } else if (x + y * 3 + tier).rem_euclid(4) < 2 {
                            lit
                        } else {
                            mid
                        };
                        self.dot(16 + x, j, shade);
                    }
                }
            }
            return;
        }
        for (i, (x, y, r)) in [
            (11, 16, 7),
            (20, 16, 7),
            (16, 17, 6),
            (8, 12, 5),
            (23, 12, 5),
            (17, 12, 7),
            (12, 9, 6),
            (20, 8, 5),
            (15, 6, 5),
        ]
        .into_iter()
        .enumerate()
        {
            self.oval(x, y, r, r - 1, base);
            self.oval(x, y - 1, r - 1, r - 2, dark);
            self.oval(x - 1, y - 2, r - 1, r - 3, mid);
            self.oval(x - 2, y - 3, r - 2, 2, lit);
            self.line(x - 3, y - 4, x - 2, y - 4, tip);
            for j in -2..=2 {
                let d = ((i as i32) * 3 + j * 5).rem_euclid(4);
                self.dot(x + j * 2, y - d, if d < 2 { mid } else { tip });
                if k == F::Osier {
                    let edge = x + j * 2;
                    self.line(
                        edge,
                        y,
                        edge,
                        y + 4 + d,
                        if j % 2 == 0 { lit } else { dark },
                    );
                    self.dot(edge, y + 3 + d, mid);
                }
            }
        }
    }

    fn lane(&mut self, mask: u32) {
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
                let grit = (x * 131 + y * 223 + x * y * 19) % 23;
                let col = match d {
                    1..=9 if grit < 2 => 0xb88853,
                    1..=9 if grit > 19 => 0xfce19a,
                    1..=9 => 0xe3b575,
                    11 => 0xc69057,
                    13 => {
                        if (x + y) % 7 != 0 {
                            0x855c40
                        } else {
                            0x987849
                        }
                    }
                    15 if grit < 7 => 0x947e49,
                    _ => continue,
                };
                self.dot(x, y, col)
            }
        }
    }
    // Mask order follows the same compass as lanes. The edge profile melts
    // consecutive banks into the inside of a rounded cove. Mid-channel texels
    // are transparent, exposing the original motion and depth tint below.
    fn bank(&mut self, mask: u32) {
        for y in 0..32i32 {
            for x in 0..32i32 {
                let mut d = 64;
                if mask == 0 {
                    d = x + y + (x - y).abs() / 4;
                } else {
                    let edges = [y, 31 - x, 31 - y, x];
                    for i in 0..4 {
                        if mask & (1 << i) == 0 {
                            continue;
                        }
                        let a = edges[i];
                        let b = edges[(i + 1) % 4];
                        let along = if i % 2 == 0 { x } else { y };
                        let wobble = match along {
                            4..=7 | 18..=23 => 1,
                            10..=12 | 26..=27 => -1,
                            _ => 0,
                        };
                        d = d.min(a - wobble);
                        if mask & (1 << ((i + 1) % 4)) != 0 {
                            d = d.min(a + b - 6);
                        }
                    }
                }
                let pebble = (x * 37 + y * 43 + x * y * 3) % 19;
                let color = match d {
                    ..=0 if pebble < 6 => 0x6e805b,
                    ..=0 => 0x9f9965,
                    1 if pebble < 6 => 0xf4d290,
                    1 => 0xdfb276,
                    2 => 0x88bd9f,
                    3 if pebble % 5 != 0 => 0xeffdd7,
                    3..=4 => 0x69e4d1,
                    5 if pebble < 10 => 0x46c2c0,
                    6 if pebble < 2 => 0xc0ffff,
                    _ => continue,
                };
                self.dot(x, y, color)
            }
        }
    }

    fn swell(&mut self, k: F) {
        for (d, y, w) in [(4, 10, 14i32), (12, 17, 15), (9, 23, 8)] {
            for u in 0..w {
                let fine = (u * 7 + y * 5) % 11;
                if fine == 1 {
                    continue;
                }
                let dx = if k == F::SwellB { (y % 3) - 1 } else { 0 };
                let x = d + u + dx;
                let v = y + (2 * u - w).abs() / 5 + dx;
                let tint = if fine > 4 { 0xe5ffff } else { 0x85d8ef };
                match k {
                    F::CurrentSouth => {
                        self.dot(x, v, tint);
                        if fine > 6 {
                            self.dot(x, v - 2, 0x358fbc);
                        }
                    }
                    F::CurrentEast => {
                        self.dot(v, x, tint);
                        if fine > 6 {
                            self.dot(v - 2, x, 0x358fbc);
                        }
                    }
                    _ => {
                        self.dot(x, v - 1, 0x429ac0);
                        self.dot(x, v, tint);
                        if fine > 6 {
                            self.dot(x + 1, v + 1, 0xb3ffff);
                        }
                    }
                }
            }
        }
    }

    fn mountain(&mut self, k: F) {
        let snowy = k == F::Glacier;
        let fields: [(i32, i32, i32, i32); 3] = if k == F::Scree {
            [(11, 7, 24, 12), (20, 8, 25, 16), (8, 6, 27, 8)]
        } else if snowy {
            [(20, 10, 23, 20), (11, 10, 26, 24), (21, 9, 27, 12)]
        } else {
            [(9, 8, 24, 16), (17, 11, 26, 24), (22, 8, 27, 14)]
        };
        for (x, w, base, h) in fields {
            for j in 0..h {
                let left = x - (w * j + j % 3) / h;
                let right = (x + (w * j + j % 4) / h).min(30);
                let spine = x - j / 6;
                let y = base - h + j;
                for i in left..=right {
                    let fissure = (i * 13 + y * 7 + i * y) % 11;
                    let snow =
                        j < h / if snowy { 2 } else { 4 } + (2 * i + fissure) % 4 && k != F::Scree;
                    let c = match (snow, i <= spine) {
                        (true, true) => {
                            if fissure < 4 {
                                0xe6ebed
                            } else {
                                0xfff8dc
                            }
                        }
                        (true, false) => {
                            if fissure < 6 {
                                0x9bb4d6
                            } else {
                                0xbad6ec
                            }
                        }
                        (false, true) => {
                            if i == left {
                                0xe8cc9e
                            } else if (i + j / 2) % 4 == 0 {
                                0x857b79
                            } else {
                                0xb0a194
                            }
                        }
                        (false, false) => {
                            if (i - j / 3).rem_euclid(5) == 0 {
                                0x414364
                            } else if fissure < 6 {
                                0x576184
                            } else {
                                0x697592
                            }
                        }
                    };
                    self.dot(i, y, c);
                }
                if j > h / 3 && j % 5 == 0 {
                    self.line(spine, y, spine + 1, y + 1, 0x393858);
                }
            }
        }
    }

    fn grove(&mut self, k: F) {
        if k == F::FirGroup || k == F::Timberline {
            for (x, base, h) in [(7, 24, 13), (24, 25, 17), (15, 27, 25)] {
                self.line(x, base, x, base - 6, DARK);
                for n in (0..h - 3).rev() {
                    let y = base - h + n;
                    let span = (1 + n / 3 - n % 4 / 2).clamp(0, 6);
                    for j in -span..=span {
                        let c = if k == F::Timberline && n % 5 < 2 {
                            if j < 1 {
                                0xfaf2dc
                            } else {
                                0x9bc4dc
                            }
                        } else if n % 4 == 3 {
                            0x17354a
                        } else if j > 0 {
                            0x1f544f
                        } else if n % 3 == 0 {
                            0x9ab659
                        } else {
                            0x45865a
                        };
                        self.dot(x + j, y + j.abs() / 3, c);
                    }
                }
            }
            return;
        }
        let [dark, mid, lit, tip] = match k {
            F::RedMaple => [0x5b2d4d, 0xac3441, 0xdf5949, 0xffb36a],
            F::Mangrove => [0x143d49, 0x21675b, 0x44a569, 0x92e067],
            _ => [0x183a3d, 0x2d6539, 0x76a646, 0xcae658],
        };
        for j in -2..=2i32 {
            self.line(16 + j, 23, 16 + j * 4, 27 + j.abs() % 2, DARK);
            self.line(16 + j, 24, 16 + 6 * j, 14 + j.abs(), BEAM);
        }
        for (x, y, r) in [
            (8, 17, 6),
            (23, 15, 7),
            (15, 16, 7),
            (8, 10, 7),
            (22, 9, 6),
            (16, 8, 7),
        ] {
            self.oval(x, y, r, r - 1, dark);
            self.oval(x, y - 1, r - 1, r - 2, mid);
            self.oval(x - 1, y - 2, r - 2, r - 3, lit);
            self.line(x - 2, y - 4, x + 1, y - 4, tip);
            for j in -3..=3 {
                self.dot(
                    x + j,
                    y - (j * 3 + x) % 4,
                    if j % 2 == 0 { mid } else { tip },
                );
                if k == F::Mangrove && j % 2 == 0 {
                    self.line(x + j * 2, y, x + j * 2, y + 5 + (j + x) % 4, lit);
                }
            }
        }
    }
    fn accent(&mut self, k: F) {
        match k {
            F::SunStar => {
                self.line(16, 6, 16, 26, LIGHT);
                self.line(5, 16, 27, 16, LIGHT);
                self.oval(16, 16, 3, 2, 0xffffff);
                self.oval(16, 16, 2, 3, 0xffffff);
            }
            F::Puff => {
                self.oval(17, 14, 8, 7, LIGHT);
                self.oval(11, 20, 5, 4, LIGHT);
                self.oval(23, 7, 3, 3, LIGHT);
            }
            F::Pike => {
                self.line(21, 25, 27, 4, INK);
                self.line(20, 25, 26, 4, WOOD);
                self.line(21, 20, 26, 5, CREAM);
                self.oval(26, 5, 2, 3, SHALE);
                self.line(27, 1, 25, 7, LIGHT);
                self.line(28, 2, 27, 6, 0xb2e1ea);
                self.line(24, 8, 27, 9, HONEY);
                self.oval(10, 18, 6, 6, INK);
                self.oval(10, 18, 5, 5, HONEY);
                self.oval(10, 18, 4, 4, 0xb43833);
                self.line(6, 16, 14, 16, 0xe66242);
                self.line(10, 14, 10, 22, CREAM);
                self.oval(10, 18, 2, 2, WOOD);
                self.oval(10, 18, 1, 1, LIGHT);
            }
            F::Standard => {
                self.line(8, 2, 8, 28, INK);
                self.line(9, 2, 9, 28, CREAM);
                self.oval(9, 3, 2, 2, 0xffffff);
                self.line(7, 5, 27, 5, INK);
                for x in 11..=26 {
                    let end = 16 + (x - 18i32).abs() / 2;
                    self.line(x, 6, x, end, 0x382539);
                    self.line(x, 6, x, end - 1, 0xffffff);
                    self.line(
                        x,
                        8,
                        x,
                        end - 3,
                        if x % 7 < 2 { 0xad9e92 } else { 0xe1e0da },
                    );
                }
                self.oval(18, 11, 4, 3, DARK);
                self.oval(18, 11, 2, 2, 0xffffff);
                self.line(18, 7, 18, 15, 0xffffff);
            }
            F::Crag => {
                for (x, w, base, h) in [(11, 9, 24, 14), (18, 10, 26, 24), (9, 7, 27, 9)] {
                    for j in 0..h {
                        let edge = w * (j + 1) / h;
                        let seam = x + j / 5;
                        let cap = j < h / 4;
                        self.line(
                            x - edge,
                            base - h + j,
                            x + edge,
                            base - h + j,
                            if cap { 0x8fb2ce } else { SHALE },
                        );
                        self.line(
                            x - edge,
                            base - h + j,
                            seam,
                            base - h + j,
                            if cap { 0xfff3d9 } else { 0xaea799 },
                        );
                        if j % 4 == 3 && !cap {
                            self.line(seam, base - h + j, seam + edge / 2, base - h + j, STONE);
                        }
                        self.dot(x - edge, base - h + j, 0xecdaab);
                    }
                }
            }
            F::Ripple => {
                for (x, y, w) in [
                    (4, 16, 6),
                    (12, 15, 12),
                    (21, 13, 6),
                    (10, 20, 8),
                    (20, 19, 3),
                ] {
                    self.line(x, y, x + w, y, 0xe4ffff)
                }
            }
            _ => {
                let (stem, high) = if k == F::DuneGrass {
                    (0xae7a40, 0xffdc83)
                } else {
                    (0x386431, 0xd5ea5f)
                };
                for x in [5i32, 9, 12, 15, 18, 22, 25] {
                    let y = 20 + (x * 11) % 7;
                    self.line(x + 1, 26, x - 2, y, stem);
                    self.line(x, 25, x + 2, y - 2, high);
                    if k == F::Bloom {
                        self.oval(
                            x + 1,
                            y - 3,
                            2,
                            2,
                            if x % 2 == 0 { LIGHT } else { 0xff7380 },
                        );
                        self.dot(x + 1, y - 3, HONEY);
                    }
                }
            }
        }
    }
}

pub(crate) fn paint(k: F) -> ImageRgba {
    let mut p = Pen(ImageRgba::new(INNER, INNER, [0; 4]));
    let i = k as usize;
    if (F::DawnHall as usize..=F::LanternLodge as usize).contains(&i) {
        let off = i - F::DawnHall as usize;
        p.home(off / 4, off % 4);
    } else if (F::DawnCitizen as usize..=F::LanternStride as usize).contains(&i) {
        let off = i - F::DawnCitizen as usize;
        p.person(off / 2, off % 2 == 1);
    } else if (F::Lane1 as usize..=F::Lane15 as usize).contains(&i) {
        p.lane((i - F::Lane1 as usize + 1) as u32);
    } else if (F::Bank1 as usize..=F::Bank15 as usize).contains(&i) {
        p.bank((i - F::Bank1 as usize + 1) as u32);
    } else {
        match k {
            F::FoamCorner => p.bank(0),
            F::CurrentEast | F::CurrentSouth | F::SwellA | F::SwellB => p.swell(k),
            F::Summit | F::Glacier | F::Scree => p.mountain(k),
            F::Timberline | F::OldOak | F::FirGroup | F::Mangrove | F::RedMaple => p.grove(k),
            F::StonePad | F::TimberFrame | F::RoofFrame | F::Ruin | F::Citadel => p.site(k),
            F::Clinker => p.sail(),
            F::TimberWagon | F::StoneWagon => p.wagon(k),
            F::Furrows | F::Sprouts | F::Barley | F::Wilt => p.field(k),
            F::Crown | F::Cedar | F::Cherry | F::CopperBeech | F::Osier | F::Cypress => p.tree(k),
            _ => p.accent(k),
        }
    }
    p.0
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "exports original atlas artwork into a fresh ASTRA_EVIDENCE folder"]
    fn settlement_sheet() {
        use eidolith_prometheus::png::encode_rgba_png;
        use std::io::Write;
        let folder = std::path::PathBuf::from(std::env::var_os("ASTRA_EVIDENCE").unwrap());
        let mut out = ImageRgba::new(
            8 * 108,
            (F::ALL.len() - F::DawnHall as usize).div_ceil(8) * 108,
            [161, 188, 110, 255],
        );
        for (i, &key) in F::ALL[F::DawnHall as usize..].iter().enumerate() {
            let image = paint(key);
            for y in 0..96 {
                for x in 0..96 {
                    let pixel = image.get(x / 3, y / 3);
                    if pixel[3] != 0 {
                        out.set(i % 8 * 108 + 6 + x, i / 8 * 108 + 6 + y, pixel);
                    }
                }
            }
        }
        let png = encode_rgba_png(out.width as u32, out.height as u32, &out.data);
        std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(folder.join("settlement-atlas.png"))
            .unwrap()
            .write_all(&png)
            .unwrap();
    }
    #[test]
    fn every_settlement_pose_is_distinct_and_set_inside_its_gutter() {
        let mut images = std::collections::BTreeSet::new();
        for &key in &F::ALL[F::DawnHall as usize..] {
            let img = paint(key);
            let solid = img.data.chunks_exact(4).filter(|p| p[3] == 255).count();
            assert!(solid > 12 && solid < INNER * INNER, "{key:?} {solid}");
            if !key.edge_to_edge() {
                for x in 0..INNER {
                    for (a, b) in [(x, 0), (0, x), (31, x), (x, 31)] {
                        assert_eq!(img.get(a, b)[3], 0, "{key:?} touches {a},{b}");
                    }
                }
            }
            assert!(images.insert(img.data), "{key:?} repeats an earlier sprite");
        }
    }
}
