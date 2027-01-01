// SPDX-License-Identifier: Apache-2.0
//! One-shot atmospheric marks for committed gameplay receipts. No terrain,
//! entity, damage or action state belongs to this module.
use crate::view::{Camera, MAX_FRAME_QUADS};
use eidolith::lumen_aion::LumenQuadInstance;
use std::collections::VecDeque;

const RECEIPT_CAP: usize = 64;
const MARK_CAP: usize = 96;
const MIN_PITCH: f32 = 10.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FxKind {
    Shock,
    Cinder,
    Splash,
    Rune,
}
impl FxKind {
    fn age_ticks(self) -> f32 {
        match self {
            Self::Shock => 2.0,
            Self::Splash => 2.5,
            Self::Cinder => 3.0,
            Self::Rune => 4.0,
        }
    }
    fn rank(self) -> u8 {
        match self {
            Self::Shock => 0,
            Self::Rune => 1,
            Self::Splash => 2,
            Self::Cinder => 3,
        }
    }
    fn color(self) -> [f32; 3] {
        match self {
            Self::Shock => [0.99, 0.73, 0.36],
            Self::Cinder => [0.98, 0.43, 0.13],
            Self::Splash => [0.46, 0.83, 0.86],
            Self::Rune => [0.71, 0.56, 0.96],
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FxReceipt {
    pub epoch: u64,
    pub tick: u64,
    /// Monotonically increasing committed event id within the epoch.
    pub serial: u64,
    pub tile: [u16; 2],
    pub kind: FxKind,
    /// Actual amount affected, in caller units. Zero never paints.
    pub changed: u16,
    pub caster: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FxStats {
    pub effects: usize,
    pub quads: usize,
    pub truncated: bool,
}

#[derive(Default)]
pub struct WorldFx {
    epoch: Option<u64>,
    tail: VecDeque<FxReceipt>,
    high_serial: Option<u64>,
    high_tick: u64,
}

impl WorldFx {
    /// For a live host accept only receipt values from the authoritative
    /// command or tick's commit branch. This is not an action dispatcher.
    pub fn observe(&mut self, r: FxReceipt) -> bool {
        if r.changed == 0 || self.epoch.is_some_and(|old| r.epoch < old) {
            return false;
        }
        if self.epoch != Some(r.epoch) {
            self.epoch = Some(r.epoch);
            self.tail.clear();
            self.high_serial = None;
            self.high_tick = 0;
        }
        if r.tick < self.high_tick || self.high_serial.is_some_and(|s| r.serial <= s) {
            return false;
        }
        self.high_tick = r.tick;
        self.high_serial = Some(r.serial);
        self.tail
            .retain(|t| ((r.tick - t.tick) as f32) < t.kind.age_ticks());
        if self.tail.len() == RECEIPT_CAP {
            self.tail.pop_front();
        }
        self.tail.push_back(r);
        true
    }

    /// Draw at the caller's actual world tick plus normalized presentation
    /// phase. Call after terrain and before any critical UI; the total frame
    /// limit lets the caller reserve room for subsequent layers.
    #[allow(clippy::too_many_arguments)]
    pub fn append(
        &self,
        epoch: u64,
        tick: u64,
        subtick: f32,
        side: u16,
        camera: Camera,
        pane: [u16; 2],
        limit: usize,
        quads: &mut Vec<LumenQuadInstance>,
    ) -> FxStats {
        let pitch = camera.pitch();
        let mut stats = FxStats::default();
        if self.epoch != Some(epoch)
            || side == 0
            || pane.contains(&0)
            || !subtick.is_finite()
            || !(MIN_PITCH..=96.).contains(&pitch)
        {
            return stats;
        }
        let origin = camera.origin(pane);
        let budget = MARK_CAP.min(MAX_FRAME_QUADS.min(limit).saturating_sub(quads.len()));
        let mut active = self
            .tail
            .iter()
            .filter_map(|r| {
                let age = tick.checked_sub(r.tick)? as f32 + subtick.clamp(0., 1.);
                let [x, y] = r.tile;
                if age >= r.kind.age_ticks() || x >= side || y >= side {
                    return None;
                }
                let center = [
                    origin[0] + (f32::from(x) + 0.5) * pitch,
                    origin[1] + (f32::from(y) + 0.5) * pitch,
                ];
                let margin = pitch * 2.7;
                if center[0] + margin < 0.
                    || center[1] + margin < 0.
                    || center[0] - margin > f32::from(pane[0])
                    || center[1] - margin > f32::from(pane[1])
                {
                    return None;
                }
                Some((r, age / r.kind.age_ticks(), center))
            })
            .collect::<Vec<_>>();
        // Reserve attention for the consequential cue; maintain deterministic
        // order across identical receipts and skip whole glyphs if too tight.
        active.sort_by_key(|(r, _, _)| (r.kind.rank(), std::cmp::Reverse(r.serial)));
        let mut scratch = Vec::with_capacity(12);
        for (r, age, center) in active {
            scratch.clear();
            glyph(r, age, center, pitch, pane, &mut scratch);
            if scratch.is_empty() {
                continue;
            }
            if stats.quads + scratch.len() > budget {
                stats.truncated = true;
                continue;
            }
            stats.effects += 1;
            stats.quads += scratch.len();
            quads.append(&mut scratch);
        }
        stats
    }
}

fn hash(v: u64) -> u32 {
    let a = (v ^ (v >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd);
    ((a ^ (a >> 33)) >> 32) as u32
}

fn gradient_quad(
    bounds: [f32; 4],
    pane: [u16; 2],
    rgb: [f32; 3],
    alphas: [f32; 2],
) -> Option<LumenQuadInstance> {
    let [x, y, r, b] = bounds;
    let x0 = x.max(0.);
    let y0 = y.max(0.);
    let x1 = r.min(f32::from(pane[0]));
    let y1 = b.min(f32::from(pane[1]));
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let [tr, tg, tb] = rgb;
    let a = |sy: f32| alphas[0] + (alphas[1] - alphas[0]) * ((sy - y) / (b - y));
    Some(LumenQuadInstance {
        x0,
        y0,
        x1,
        y1,
        u0: 0.,
        v0: 0.,
        u1: 1.,
        v1: 1.,
        tr,
        tg,
        tb,
        ta: a(y0),
        br: tr,
        bg: tg,
        bb: tb,
        ba: a(y1),
        flags: 0,
    })
}

fn glyph(
    r: &FxReceipt,
    p: f32,
    c: [f32; 2],
    pitch: f32,
    pane: [u16; 2],
    out: &mut Vec<LumenQuadInstance>,
) {
    let strength = (f32::from(r.changed).sqrt() / 5.0).clamp(0.30, 1.0);
    let zoom = ((pitch - 8.) / 14.).clamp(0.22, 1.);
    let alpha = (1. - p).powi(2) * zoom * (0.74 + 0.23 * strength);
    if alpha < 0.012 {
        return;
    }
    let rgb = r.kind.color();
    let [cx, cy] = c;
    let tone = hash(r.serial ^ r.tick.rotate_left(13) ^ r.caster.unwrap_or(0));
    let phase = (tone & 255) as f32 / 255.0 * std::f32::consts::TAU;
    let mut add = |x: f32, y: f32, w: f32, h: f32, a: f32, b: f32, shade: f32| {
        if let Some(q) = gradient_quad(
            [x - w, y - h, x + w, y + h],
            pane,
            rgb.map(|v| v * shade),
            [a * alpha, b * alpha],
        ) {
            out.push(q);
        }
    };
    match r.kind {
        FxKind::Shock | FxKind::Rune => {
            let radius = (0.24 + (0.54 + 0.58 * strength) * p.sqrt()) * pitch;
            let n = if r.kind == FxKind::Shock { 8 } else { 6 };
            for i in 0..n {
                let a = phase + i as f32 * std::f32::consts::TAU / n as f32;
                let (sin, cos) = a.sin_cos();
                let (x, y) = (cx + cos * radius, cy + sin * radius * 0.68);
                let wide = pitch * (0.034 + 0.034 * (1. - p));
                let tall = pitch * (0.025 + 0.040 * ((n - i) as f32 / n as f32));
                add(x, y, wide, tall, 0.92, 0.29, 0.94);
            }
            let center = (1. - p) * pitch * 0.10;
            add(cx, cy, center, center * 0.47, 0.58, 0.19, 1.);
            if r.kind == FxKind::Rune {
                let y = cy - pitch * (0.15 + 0.52 * p);
                add(cx, y, center * 0.45, center * 1.3, 0.75, 0.21, 0.94);
            }
        }
        FxKind::Splash | FxKind::Cinder => {
            let splash = r.kind == FxKind::Splash;
            let count = if splash { 7 } else { 6 };
            for i in 0..count {
                let n = hash(u64::from(tone).wrapping_add(i as u64 * 29));
                let lateral = (n & 255) as f32 / 255. - 0.5;
                let lift = ((n >> 8) & 63) as f32 / 63.;
                let spread = if splash {
                    0.25 + 1.28 * p
                } else {
                    0.26 + 0.48 * p
                };
                let x = cx + pitch * (lateral * spread + p * if splash { 0.0 } else { 0.21 });
                let y = cy
                    - pitch
                        * (0.04
                            + (0.18 + 0.72 * lift)
                                * (if splash { 4. * p * (1. - p) } else { p.sqrt() }));
                let w = pitch * (0.019 + 0.042 * lift * (1. - p));
                let h = w * if splash { 1.40 } else { 0.78 };
                add(x, y, w, h, 0.95, 0.30, 0.77 + 0.23 * lift);
            }
            let glow = pitch * (0.18 + 0.26 * strength) * p.sqrt().max(0.16);
            add(cx, cy, glow, pitch * 0.037, 0.45, 0.04, 0.76);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rec(serial: u64, kind: FxKind) -> FxReceipt {
        FxReceipt {
            epoch: 7,
            tick: 21,
            serial,
            kind,
            tile: [10, 10],
            changed: 14,
            caster: Some(31),
        }
    }
    #[test]
    fn timing_is_epoch_bound_and_a_zero_or_duplicate_receipt_does_not_draw() {
        let mut w = WorldFx::default();
        let r = rec(1, FxKind::Rune);
        assert!(!w.observe(FxReceipt { changed: 0, ..r }));
        assert!(w.observe(r));
        assert!(!w.observe(r));
        assert!(!w.observe(FxReceipt { epoch: 6, ..r }));
        let pane = [512; 2];
        let cam = Camera::fit(32, pane);
        let mut q = vec![];
        for (epoch, tick) in [(8, 21), (7, 20), (7, 25)] {
            assert_eq!(
                w.append(epoch, tick, 0., 32, cam, pane, 570, &mut q),
                FxStats::default()
            );
        }
        assert_eq!(w.append(7, 21, 0.4, 32, cam, pane, 570, &mut q).effects, 1);
        assert!(w.observe(FxReceipt {
            epoch: 8,
            serial: 0,
            ..r
        }));
        assert!(
            w.append(7, 21, 0.4, 32, cam, pane, 570, &mut vec![])
                .effects
                == 0
        );
    }
    #[test]
    fn world_anchored_particles_reproject_and_change_only_on_new_phase() {
        let mut w = WorldFx::default();
        assert!(w.observe(rec(1, FxKind::Splash)));
        let pane = [320; 2];
        let mut c = Camera::fit(32, pane);
        c.zoom_at(32, pane, [160.; 2], 2.);
        c.pan(32, pane, [72.; 2]);
        let render = |c, p| {
            let mut q = vec![];
            let n = w.append(7, 21, p, 32, c, pane, 100, &mut q);
            assert!(n.effects == 1 && q.iter().all(|q| q.flags == 0 && q.ta >= 0. && q.ba >= 0.));
            q
        };
        let first = render(c, 0.35);
        c.pan(32, pane, [3., -2.]);
        let moved = render(c, 0.35);
        assert_eq!(first.len(), moved.len());
        for (a, b) in first.iter().zip(&moved) {
            assert!((b.x0 - a.x0 - 3.).abs() < 0.001 && (b.y0 - a.y0 + 2.).abs() < 0.001);
            assert_eq!(a.ta, b.ta);
        }
        assert_ne!(moved[0].y0, render(c, 0.80)[0].y0);
    }
    #[test]
    fn strong_cue_precedes_minor_marks_and_draw_counts_are_hard_bounded() {
        let mut w = WorldFx::default();
        assert!(w.observe(rec(1, FxKind::Cinder)));
        assert!(w.observe(rec(2, FxKind::Shock)));
        let p = [512; 2];
        let c = Camera::fit(32, p);
        let mut q = vec![];
        let n = w.append(7, 21, 0.4, 32, c, p, 9, &mut q);
        assert_eq!((n.effects, n.quads, n.truncated), (1, 9, true));
        assert_eq!(q[0].tr, 0.99 * 0.94);
        for j in 3..90 {
            assert!(w.observe(rec(j, FxKind::Rune)));
        }
        assert_eq!(w.tail.len(), RECEIPT_CAP);
        q.clear();
        let n = w.append(7, 21, 0.4, 32, c, p, MAX_FRAME_QUADS, &mut q);
        assert!(n.truncated && n.quads <= MARK_CAP && n.quads == q.len());
    }
}

crate::civilizations::freezer::variants!(FxKind {0=>Shock, 1=>Cinder, 2=>Splash, 3=>Rune});
crate::civilizations::freezer::fields!(FxReceipt { epoch, tick, serial, tile, kind, changed, caster });
crate::civilizations::freezer::fields!(WorldFx { epoch, tail, high_serial, high_tick });
