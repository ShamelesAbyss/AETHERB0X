// SPDX-License-Identifier: Apache-2.0
//! The Rivetkin workshops have paired brass pipes, flanged copper ribs,
//! patinated roofs and a conspicuous gear window over the main gate.
use super::*;

const PATINA: u32 = 0x1daba4;
const SHADE: u32 = 0x145057;
const GLOW: u32 = 0x80efe0;
const BRASS: u32 = 0xe89638;
const COPPER: u32 = 0x994a36;
const OLIVE: u32 = 0x91cb57;
const LIME: u32 = 0xd6f083;
const SWAMP: u32 = 0x457545;

impl Pen {
    fn stack(&mut self, x: i32, y: i32) {
        self.rect(x - 2, y, x + 2, 22, INK);
        self.rect(x - 1, y, x + 1, 22, COPPER);
        self.line(x - 1, y, x - 1, 21, HONEY);
        self.rect(x - 2, y, x + 2, y + 1, BRASS);
        self.line(x - 1, y, x + 2, y, CREAM);
        for t in [y + 4, y + 7] {
            self.line(x - 2, t, x + 2, t, SHADE);
            self.dot(x - 1, t, GLOW);
        }
    }

    fn wheel_window(&mut self, x: i32, y: i32, r: i32) {
        self.oval(x, y, r + 1, r + 1, INK);
        for (a, b) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
            self.rect(
                x + a * r - 1,
                y + b * r - 1,
                x + a * r + 1,
                y + b * r + 1,
                BRASS,
            );
        }
        self.oval(x, y, r, r, BRASS);
        self.oval(x, y, r - 1, r - 1, DARK);
        self.line(x - r + 1, y, x + r - 1, y, HONEY);
        self.line(x, y - r + 1, x, y + r - 1, HONEY);
        self.dot(x, y, LIGHT);
    }

    pub(super) fn rivet_home(&mut self, v: usize) {
        let (l, r, eaves, x, radius) = [
            (3, 28, 15, 15, 11),
            (6, 24, 17, 15, 9),
            (8, 24, 13, 16, 7),
            (4, 26, 16, 13, 8),
        ][v];
        self.rect(l - 1, 23, r + 1, 26, INK);
        self.rect(l, 24, r, 25, STONE);
        self.line(l, 24, r - 3, 24, CREAM);
        if v == 0 {
            self.stack(5, 4);
            self.stack(26, 3);
            self.rect(8, 9, 24, 17, SHADE);
            self.line(16, 2, 16, 10, INK);
            self.rect(17, 1, 22, 3, PATINA);
            self.line(17, 1, 22, 1, GLOW);
            self.dot(19, 2, LIGHT);
        } else {
            self.stack([0, 24, 23, 25][v], [0, 8, 3, 7][v]);
        }
        self.rect(l, eaves - 2, r, 23, INK);
        self.rect(l + 1, eaves, r - 1, 23, COPPER);
        self.rect(l + 2, eaves, r - 5, 22, WOOD);
        for post in (l + 1..r).step_by(5) {
            self.line(post, eaves, post, 23, BEAM);
            self.dot(post, 22, CREAM);
        }
        for side in [l + 3, r - 3] {
            self.pane(side, 20);
        }
        self.oval(x, eaves - 3, radius + 1, 7, INK);
        self.oval(x, eaves - 3, radius, 6, SHADE);
        self.oval(x - 1, eaves - 4, radius - 2, 5, PATINA);
        for d in [-1, 1] {
            self.line(x + 2 * d, eaves - 8, x + 5 * d, eaves - 2, SHADE);
            self.line(x + 2 * d, eaves - 8, x + 4 * d, eaves - 2, GLOW);
        }
        self.rect(l - 1, eaves - 1, r + 1, eaves + 1, INK);
        self.line(l, eaves, r, eaves, BRASS);
        for i in (l + 1..r).step_by(3) {
            self.dot(i, eaves, CREAM);
        }
        if v == 2 {
            self.rect(6, 16, 25, 17, SHADE);
            self.line(7, 16, 24, 16, GLOW);
            self.line(8, 15, 23, 15, BRASS);
        }
        if v == 3 {
            self.rect(19, 13, 28, 17, SHADE);
            for i in [19, 23, 27] {
                self.rect(i, 13, i + 1, 17, CREAM);
            }
            self.line(19, 17, 28, 17, BRASS);
            self.rect(19, 19, 25, 22, INK);
            self.rect(20, 20, 24, 21, HONEY);
        }
        self.oval(x, 21, 4, 4, INK);
        self.rect(x - 4, 21, x + 4, 24, INK);
        self.oval(x, 21, 3, 3, SHADE);
        self.rect(x - 3, 21, x + 3, 23, SHADE);
        self.line(x, 19, x, 23, INK);
        self.dot(x + 1, 21, HONEY);
        self.line(x - 4, 25, x + 4, 25, STONE);
        self.wheel_window(x, eaves - 4, if v == 0 { 5 } else { 3 });
    }

    pub(super) fn rivet_badge(&mut self) {
        self.rect(1, 2, 6, 11, INK);
        self.rect(2, 3, 5, 12, PATINA);
        self.line(1, 2, 6, 2, GLOW);
        self.oval(3, 7, 2, 2, BRASS);
        self.dot(3, 7, INK);
        self.line(2, 12, 1, 14, SHADE);
        self.line(5, 12, 6, 14, PATINA);
        // Short three-tooth comb in the separate crest slot.
        self.rect(1, 20, 6, 21, SHADE);
        for (x, h) in [(1, 18), (3, 17), (5, 19)] {
            self.rect(x, h, x + 1, 20, BRASS);
            self.dot(x, h, CREAM);
        }
    }

    pub(super) fn goblin(&mut self, back: bool) {
        if !back {
            self.rivet_badge();
        }
        for d in [-1, 1] {
            let x = 20 + d * 3;
            self.rect(x - 2, 22, x + 1, 26, INK);
            self.rect(x - 1, 23, x, 24, COPPER);
            self.line(x - 1, 25, x + 1, 25, BRASS);
            self.dot(x + 2, 26, DARK);
        }
        self.rect(14, 16, 26, 22, INK);
        self.rect(15, 17, 25, 21, SHADE);
        self.rect(16, 17, 22, 20, PATINA);
        self.line(16, 20, 24, 20, COPPER);
        self.dot(20, 20, HONEY);
        for x in [14, 26] {
            self.oval(x, 18, 2, 2, INK);
            self.oval(x, 18, 1, 1, BRASS);
            self.rect(x - 1, 20, x + 1, 22, INK);
            self.rect(x, 20, x + 1, 21, OLIVE);
        }
        // Wide folded ears, olive cheeks, oilskin cap and jeweller's lens.
        for d in [-1, 1] {
            for j in 0..6 {
                let x = 20 + d * (10 - j);
                self.line(x, 8 + j / 2, x, 9 + j, INK);
                if j > 0 {
                    self.line(x, 9 + j / 2, x, 8 + j, OLIVE);
                }
                self.dot(x, 9 + j / 2, LIME);
                if j > 2 {
                    self.dot(x, 8 + j, 0xd58c63);
                }
            }
            self.dot(20 + d * 7, 13, HONEY);
        }
        self.oval(20, 12, 7, 6, INK);
        self.oval(20, 12, 6, 5, SWAMP);
        self.oval(20, 12, 5, 4, OLIVE);
        self.line(15, 10, 23, 10, LIME);
        self.oval(19, 8, 6, 3, INK);
        self.oval(19, 8, 5, 2, COPPER);
        self.line(15, 7, 21, 6, HONEY);
        self.line(14, 9, 25, 9, BRASS);
        if back {
            self.rect(15, 10, 25, 12, DARK);
            self.rect(18, 10, 20, 12, BRASS);
            self.dot(19, 11, INK);
            self.line(15, 17, 23, 21, COPPER);
            self.line(16, 17, 24, 21, HONEY);
        } else {
            self.oval(18, 12, 3, 3, INK);
            self.oval(18, 12, 2, 2, BRASS);
            self.oval(18, 12, 1, 1, SHADE);
            self.dot(17, 11, LIGHT);
            self.rect(23, 11, 24, 13, INK);
            self.dot(23, 11, LIGHT);
            self.line(22, 13, 26, 14, LIME);
            self.dot(25, 15, SWAMP);
            self.line(19, 16, 23, 16, DARK);
            self.dot(20, 15, CREAM);
        }
    }
}
