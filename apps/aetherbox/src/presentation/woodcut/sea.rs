// SPDX-License-Identifier: Apache-2.0
//! Sixteen coast masks plus four sheets of foam and reflected light.
//! The aprons are painted on the wet side of the terrain boundary.
use super::{Pen, BEAM, CREAM, DARK, F, HONEY, INK, LIGHT, WOOD};

impl Pen {
    pub(super) fn sail(&mut self) {
        // Double rig, saffron pennant and striped square sail. The cardinal
        // heading is mirrored by the hull renderer. Ripples belong to water.
        self.line(13, 2, 13, 23, INK);
        self.line(14, 2, 14, 22, BEAM);
        self.line(13, 4, 2, 21, DARK);
        self.line(14, 4, 29, 18, DARK);
        self.line(1, 20, 8, 21, BEAM);
        self.line(24, 20, 30, 16, BEAM);
        self.line(14, 2, 24, 2, 0x8f2442);
        self.line(14, 3, 22, 3, 0xec4930);
        self.line(14, 4, 18, 4, HONEY);
        self.dot(13, 1, LIGHT);
        self.line(11, 6, 24, 5, DARK);
        for i in 0..13 {
            let belly = i * (13 - i) / 12;
            let end = 25 + belly / 2;
            let start = 14 + belly;
            let y = 6 + i;
            self.line(start - 1, y, end, y, DARK);
            let fill = match i {
                1 | 2 | 9 | 10 => 0xc33436,
                3 | 11 => 0xf77932,
                0 | 12 => HONEY,
                _ => CREAM,
            };
            self.line(start, y, end - 1, y, fill);
            self.dot(end - 1, y, if i % 8 < 3 { 0xff9b43 } else { LIGHT });
            self.dot(start, y, if i % 8 < 3 { 0x973437 } else { 0xdd8644 });
            let edge = 11 - (i * 7 / 12);
            self.line(edge - 1, y, 11, y, BEAM);
            self.line(edge, y, 11, y, if i > 9 { HONEY } else { CREAM });
            self.dot(edge, y, LIGHT);
        }
        self.line(10, 19, 28, 19, INK);
        self.line(1, 19, 7, 19, INK);
        self.line(2, 20, 9, 20, HONEY);
        self.line(23, 20, 29, 17, HONEY);
        self.line(8, 21, 28, 21, BEAM);
        for (i, color) in [INK, HONEY, BEAM, WOOD, DARK, 0x204669, INK]
            .into_iter()
            .enumerate()
        {
            let i = i as i32;
            self.line(2 + i, 21 + i, 29 - i, 21 + i, color);
        }
        for i in [6, 11, 16, 21] {
            self.rect(i, 23, i + 2, 25, DARK);
            self.dot(i + 1, 23, LIGHT);
            self.line(i + 1, 24, i + 2, 24, HONEY);
        }
        self.rect(28, 17, 29, 19, BEAM);
        self.dot(29, 17, LIGHT);
        self.line(2, 18, 6, 18, HONEY);
        self.rect(3, 16, 5, 17, 0x724039);
        self.dot(4, 16, LIGHT);
    }

    pub(super) fn bank(&mut self, mask: u32, salt: u32) {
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
                        // The wash is anchored at either end so adjacent
                        // beach segments always meet at the same waterline.
                        let notch = (salt.rotate_left((along / 4) as u32) >> 29) as i32;
                        let wobble = match along {
                            3..=7 | 21..=24 => 1,
                            8..=10 => 2,
                            14..=16 | 26..=28 => -1,
                            _ => 0,
                        };
                        let wave = if (3..=28).contains(&along) {
                            wobble + notch / 3
                        } else {
                            0
                        };
                        d = d.min(a - wave);
                        // A mound of raised sand where two dry faces meet.
                        if mask & (1 << ((i + 1) % 4)) != 0 {
                            d = d.min(a + b - 11);
                        }
                    }
                }
                let pebble = (x * 37 + y * 43 + x * y * 3) % 19;
                let (color, alpha) = match d {
                    ..=-1 if pebble < 6 => (0x556761, 255),
                    ..=-1 => (0xa68556, 255),
                    0 if pebble < 6 => (0xf4d290, 255),
                    0 => (0xe2b77c, 255),
                    1 => (0xa4c5a6, 240),
                    2 => (0x45ac9c, 215),
                    3 if pebble % 4 != 0 => (0xfff5d1, 253),
                    4 if pebble % 5 != 1 => (0xbdf4df, 226),
                    3..=5 => (0x5bd9c1, 165),
                    6..=7 if pebble < 6 => (0xbdebd7, 140),
                    6..=8 => (0x52bfae, 64),
                    9 if pebble < 3 => (0xeffae5, 164),
                    _ => continue,
                };
                self.spray(x, y, color, alpha)
            }
        }
    }

    fn spray(&mut self, x: i32, y: i32, c: u32, a: u8) {
        // One-bit alpha keeps the atlas silhouette and gutters exact.
        // Stipple the foam coverage inside the cell at bake time.
        if (x * 137 + y * 79 + x * y * 3) % 255 < i32::from(a) {
            self.dot(x, y, c);
        }
    }

    pub(super) fn swell(&mut self, k: F) {
        match k {
            F::CurrentEast | F::CurrentSouth => {
                // A rolling lip with a scalloped line of spray behind it.
                let mut foam = |x, y, c, a| {
                    if k == F::CurrentEast {
                        self.spray(y, x, c, a)
                    } else {
                        self.spray(x, y, c, a)
                    }
                };
                for x in 1..=30i32 {
                    let salt = (x * 37 + x * x * 5) % 19;
                    let y = 13 + (x - 14).abs() / 6 + ((x + 2) % 8 - 4).abs() / 2;
                    if salt < 16 {
                        foam(x, y + 3, 0x215582, 110);
                        foam(x, y + 1, 0x71f4ec, 215);
                        foam(x, y, 0xf3fff9, 245);
                    }
                    if salt < 7 {
                        foam(x, y - 1, 0xc3ffee, 210);
                    }
                    if salt < 3 {
                        foam(x, y - 4, 0xdaffff, 190);
                    }
                    if (5..13).contains(&x) || (20..24).contains(&x) {
                        foam(x, y + 6, 0x9cfdf8, 146);
                    }
                }
            }
            _ => {
                // Alternating broken pools of near-white light let the same
                // cut take on honey, pewter or moon-blue from the live sky.
                let b = k == F::SwellB;
                for (i, (start, y, len)) in [
                    (3, 3, 8),
                    (12, 7, 13),
                    (6, 12, 16),
                    (21, 14, 8),
                    (2, 18, 16),
                    (14, 22, 16),
                    (10, 26, 7),
                    (22, 29, 4),
                ]
                .into_iter()
                .enumerate()
                {
                    if b && i % 3 == 1 {
                        continue;
                    }
                    for j in 0i32..len {
                        let x = start + j;
                        let y = y + if b { (j * 2 - len).abs() / 6 } else { j / 9 };
                        let salt = (x * 59 + y * 19 + x * y) % 23;
                        if salt > 19 {
                            continue;
                        }
                        self.spray(x, y + 1, 0x76e9ff, 102);
                        self.spray(
                            x,
                            y,
                            if salt < 12 { 0xffffff } else { 0xa6f9ff },
                            if i % 3 == 0 { 173 } else { 243 },
                        );
                    }
                }
            }
        }
    }
}
