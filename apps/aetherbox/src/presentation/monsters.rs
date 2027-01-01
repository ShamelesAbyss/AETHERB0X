// SPDX-License-Identifier: Apache-2.0
//! The hitbox rig is authoritative. Decorative joints, flame and gait are
//! evaluated from its pose and the display fraction, with no state or RNG.
use crate::{
    calamities::{CalamityKind, Encounter, ReceiptKind},
    studio::{StudioAtlas, StudioFrame as F},
    studio_view::Drawing,
    view::{Camera, MAX_FRAME_QUADS},
    World,
};
use eidolith::{
    boss_engine::{BossActionState as Action, BossActor2D, BossPart, BossPartKind as Part},
    lumen_aion::LumenQuadInstance as Quad,
};

type Tint = [f32; 4];
type Point = [f32; 2];
const HUD: usize = 2000;
const PER_ACTOR: usize = 48;
const FULL: [u8; 4] = [0, 0, 32, 32];
const WHITE: Tint = [1.; 4];
const COAL: Tint = [0.26, 0.21, 0.30, 1.];

struct Brush<'a> {
    sheet: &'a StudioAtlas,
    frame: &'a mut Vec<Quad>,
    origin: Point,
    pitch: f32,
    pane: [u16; 2],
    end: usize,
    fine: bool,
}

impl Brush<'_> {
    fn cut(
        &mut self,
        card: F,
        [l, t, r, b]: [u8; 4],
        [x, y]: Point,
        [w, h]: Point,
        color: Tint,
        flip: bool,
    ) {
        if self.frame.len() >= self.end {
            return;
        }
        let [u, v, s, d] = self.sheet.uv(card);
        let col = |a: u8| u + f32::from(a) * (s - u) / 32.;
        let row = |a: u8| v + f32::from(a) * (d - v) / 32.;
        let (l, r) = if flip { (r, l) } else { (l, r) };
        let left = self.origin[0] + (x - w * 0.5) * self.pitch;
        let top = self.origin[1] + (y - h * 0.5) * self.pitch;
        if let Some(q) = (Drawing {
            bounds: [left, top, left + w * self.pitch, top + h * self.pitch],
            uv: [col(l), row(t), col(r), row(b)],
            color,
        })
        .clipped(self.pane)
        {
            self.frame.push(q);
        }
    }

    fn glint(&mut self, at: Point, span: f32, color: Tint) {
        self.cut(F::CalamityGlint, FULL, at, [span; 2], color, false);
    }

    fn shadow(&mut self, [x, y]: Point, w: f32) {
        if self.fine {
            self.cut(
                F::Puff,
                FULL,
                [x, y + 0.42],
                [w, w * 0.45],
                [0.11, 0.06, 0.19, 0.52],
                false,
            );
        }
    }
}

struct Pose {
    time: f32,
    lineage: u64,
    charge: f32,
    firing: bool,
    stagger: bool,
    recovering: bool,
}

impl Pose {
    fn new(a: &BossActor2D, seed: u64, progress: f32) -> Self {
        let age = 1. - progress.clamp(0., 1.);
        let time = (a.time_acc - age / 30.).max(0.);
        let lineage = (seed ^ u64::from(a.id))
            .wrapping_mul(0x9e37_79b9_7f4a_7c15)
            .rotate_left(17);
        let firing = a.action_state == Action::Executing;
        let charge = if a.action_state == Action::Telegraph {
            let total = a
                .active_attack_idx
                .and_then(|i| a.attacks.get(i))
                .map_or(1., |s| f32::from(s.telegraph_ticks.max(1)));
            0.16 + 0.84 * (1. - (f32::from(a.state_ticks) + age) / total).clamp(0., 1.)
        } else if firing {
            1.
        } else {
            0.
        };
        Self {
            time,
            lineage,
            charge,
            firing,
            stagger: a.action_state == Action::Staggered,
            recovering: a.action_state == Action::RecoveryOpening,
        }
    }

    fn skin(&self, dragon: bool) -> Tint {
        let palettes = if dragon {
            [
                WHITE,
                [1., 0.8, 0.98, 1.],
                [1., 0.94, 0.69, 1.],
                [0.96, 0.74, 0.87, 1.],
            ]
        } else {
            [
                WHITE,
                [0.78, 0.91, 1., 1.],
                [1., 1., 0.7, 1.],
                [0.92, 0.74, 1., 1.],
            ]
        };
        let mut color = palettes[(self.lineage % 4) as usize];
        if self.stagger {
            color[1] *= 0.61;
            color[2] *= 0.66;
        }
        color
    }

    fn pulse(&self) -> f32 {
        0.5 + 0.5 * (self.time * 16.).sin()
    }
}

fn hurt(part: &BossPart, mut color: Tint) -> Tint {
    if part.broken {
        return COAL;
    }
    let hp = (part.hp / part.max_hp.max(1.)).clamp(0., 1.);
    color[1] *= 0.43 + 0.57 * hp;
    color[2] *= 0.5 + 0.5 * hp;
    color
}

fn dragon(p: &mut Brush<'_>, a: &BossActor2D, s: &Pose) {
    let (x, y) = (a.x, a.y);
    let skin = s.skin(true);
    let phase = s.time * 4. + (s.lineage % 29) as f32;
    let droop = if s.stagger {
        0.25
    } else if s.recovering {
        0.12
    } else {
        0.
    };
    p.shadow([x, y], 3.25);
    for part in a.parts.iter().filter(|q| q.kind == Part::ShieldWing) {
        let hand = part.offset_x.signum();
        let left = hand < 0.;
        if part.broken {
            p.cut(
                F::Cindercoil,
                [18, 0, 32, 15],
                [x + hand * 0.58, y + 0.16],
                [0.83, 0.58],
                COAL,
                left,
            );
            continue;
        }
        let w = ((part.world_x - x).abs() - 0.16) / 0.52;
        let h = 1.98 + 0.17 * s.charge;
        let color = hurt(part, skin);
        // Short folds bend from the shoulder to the moving shield.
        // Keep the outer membrane and the knuckle at the real guard position.
        let cuts: &[u8] = if p.fine {
            &[0, 2, 4, 6, 8, 10, 21]
        } else {
            &[0, 6, 21]
        };
        for pair in cuts.windows(2) {
            let (l, r) = (pair[0], pair[1]);
            let mid = f32::from(l + r) * 0.5;
            let reach = (mid / 10.).min(1.);
            let cy = (y - 0.42) * (1. - reach) + (part.world_y - 0.17) * reach;
            p.cut(
                F::Cindercoil,
                [l, 18, r, 32],
                [x + hand * (0.16 + mid * w / 21.), cy],
                [f32::from(r - l) * w / 21., h],
                color,
                left,
            );
        }
        if p.fine {
            p.glint(
                [part.world_x, part.world_y],
                0.31 + 0.1 * s.pulse(),
                [1., 0.95, 0.64, 0.91],
            );
        }
    }

    if let Some(spur) = a.parts.iter().find(|q| q.kind == Part::AppendageWeapon) {
        // The haft bends while the terminal barb remains on its attack part.
        for i in (1..=3).rev() {
            let f = i as f32 * 0.25;
            let bend = f * (1. - f) * (phase - 2. * f).sin() * 1.7;
            let width = 1.03 - 0.66 * f;
            p.cut(
                F::Cindercoil,
                [18, 0, 32, 15],
                [
                    x + (spur.world_x - x) * f + bend,
                    y + (spur.world_y - y) * f,
                ],
                [width, 0.91],
                skin,
                bend < 0.,
            );
        }
        if !spur.broken {
            p.cut(
                F::Cindercoil,
                [21, 16, 32, 32],
                [spur.world_x, spur.world_y],
                [0.73, 1.12 + s.charge * 0.18],
                hurt(spur, skin),
                s.lineage & 4 != 0,
            );
        }
    }

    p.cut(
        F::Cindercoil,
        [18, 0, 32, 15],
        [x, y],
        [1.44, 1.51],
        skin,
        false,
    );
    let dx = (a.vx * 0.013).clamp(-0.16, 0.16) + 0.06 * phase.sin();
    let crown_y = y - 0.81 + 0.074 * phase.cos() - s.charge * 0.14 + droop;
    let width = 1.66 + (s.lineage % 5) as f32 * 0.049;
    let mouth = [x + dx, crown_y + 0.55];
    p.cut(
        F::Cindercoil,
        [0, 14, 18, 18],
        [mouth[0], mouth[1] + 0.25 + 0.23 * s.charge],
        [width, 0.35],
        skin,
        false,
    );
    if s.charge > 0. {
        let hot = [mouth[0], mouth[1] + 0.08 + 0.11 * s.charge];
        p.glint(hot, 0.23 + 0.38 * s.charge, [1., 0.4, 0.22, 1.]);
        p.cut(
            F::SunStar,
            FULL,
            hot,
            [0.29 + 0.23 * s.charge; 2],
            WHITE,
            false,
        );
    }
    p.cut(
        F::Cindercoil,
        [0, 0, 18, 14],
        [x + dx, crown_y + 0.1],
        [width, 1.39],
        skin,
        false,
    );
}

fn skitter(p: &mut Brush<'_>, a: &BossActor2D, s: &Pose) {
    let (x, y) = (a.x, a.y);
    let skin = s.skin(false);
    let stride = (a.vx.hypot(a.vy) * 0.23).min(1.);
    let phase = s.time * 13. + (s.lineage % 31) as f32;
    let plate = [18, 0, 32, 15];
    if let Some(chain) = &a.chain {
        for (i, (&cx, &cy)) in chain
            .seg_x
            .iter()
            .zip(&chain.seg_y)
            .enumerate()
            .skip(1)
            .rev()
        {
            let part = a.parts.iter().find(|q| q.segment_index == Some(i));
            let broken = part.is_some_and(|q| q.broken);
            let size = 1.58 - i as f32 * 0.086;
            let gait = (phase - i as f32 * 2.6).sin() * stride;
            p.shadow([cx, cy], size * 1.18);
            if p.fine && !broken {
                // Place the shoulder on the local normal. On a horizontal
                // chain one row of legs must crawl above the plates.
                let dx = cx - chain.seg_x[i - 1];
                let dy = cy - chain.seg_y[i - 1];
                let len = dx.hypot(dy).max(0.001);
                for side in [-1., 1.] {
                    let reach = size * (0.48 + gait * side * 0.057) / len;
                    let hand = if dy.abs() > 0.1 {
                        side * dy.signum()
                    } else {
                        side
                    };
                    let up = side * dx > 0.13;
                    let cut = if up {
                        [16, 32, 32, 16]
                    } else {
                        [16, 16, 32, 32]
                    };
                    p.cut(
                        F::Flintskitter,
                        cut,
                        [
                            cx + dy * side * reach + hand * size * 0.14,
                            cy - dx * side * reach + gait * side * 0.12,
                        ],
                        [size * 0.83, size * 0.84],
                        skin,
                        hand < 0.,
                    );
                }
            }
            let shield = part.is_some_and(|q| q.kind == Part::ArmorPlate);
            let tint = if shield { [1., 0.83, 0.4, 1.] } else { skin };
            let color = part.map_or(tint, |q| hurt(q, tint));
            let span = if broken { size * 0.72 } else { size };
            p.cut(
                F::Flintskitter,
                plate,
                [cx, cy],
                [span, span * 0.94],
                color,
                i % 2 == 0,
            );
            if shield && !broken {
                p.glint([cx, cy], 0.68, [1., 0.91, 0.42, 1.]);
            } else if broken {
                p.glint([cx, cy], 0.52, [1., 0.22, 0.17, 1.]);
            }
        }
    }
    let span = 1.47 + (s.lineage % 5) as f32 * 0.047;
    p.shadow([x, y], span * 1.67);
    for q in a.parts.iter().filter(|q| q.kind == Part::AppendageWeapon) {
        let side = q.offset_x.signum();
        let twitch = 0.069 * (phase + side).sin();
        let hinge = [q.world_x - side * 0.15, q.world_y - 0.23];
        p.cut(
            F::Flintskitter,
            plate,
            hinge,
            [0.66, 0.72],
            hurt(q, skin),
            side < 0.,
        );
        if !q.broken {
            let open = if s.firing { -0.18 } else { 0.22 * s.charge };
            let reach = if s.firing { 0.28 } else { 0. };
            p.cut(
                F::Flintskitter,
                [0, 16, 16, 32],
                [
                    q.world_x + side * (twitch + open),
                    q.world_y + twitch + reach,
                ],
                [1.12, 1.18 + s.charge * 0.19],
                hurt(q, skin),
                side < 0.,
            );
        }
    }
    let lift = if s.stagger {
        0.07
    } else {
        -0.08 - 0.17 * s.charge
    };
    p.cut(
        F::Flintskitter,
        [0, 0, 18, 16],
        [x, y + lift + 0.035 * phase.sin()],
        [span, 1.46],
        skin,
        false,
    );
}

fn signals(p: &mut Brush<'_>, w: &World, e: &Encounter, s: &Pose) {
    let a = &e.boss;
    let [x, y] = [a.x, a.y];
    let exposed = a
        .parts
        .iter()
        .filter(|q| q.kind == Part::CoreWeakPoint)
        .filter_map(|q| q.parent_guard_part)
        .any(|id| a.parts.iter().any(|q| q.id == id && q.broken));
    if exposed {
        let heart = [x, y + 0.31];
        p.glint(heart, 0.75, [1., 0.09, 0.12, 1.]);
        p.cut(
            F::SunStar,
            FULL,
            heart,
            [0.39 + 0.13 * s.pulse(); 2],
            WHITE,
            false,
        );
    }
    if s.charge > 0. {
        // The converging sparks count down a real telegraph. They are small
        // upright stars to distinguish them from diamond-shaped projectiles.
        let r = if s.firing {
            1.84 - 0.25 * f32::from(a.state_ticks)
        } else {
            1.96 - 1.4 * s.charge
        };
        let n = if p.fine { 6 } else { 3 };
        for k in 0..n {
            let t = s.time * 3. + std::f32::consts::TAU * k as f32 / n as f32;
            let span = 0.28 + 0.39 * s.charge;
            p.cut(
                F::SunStar,
                FULL,
                [x + r * t.cos(), y + r * t.sin()],
                [span; 2],
                [1., 0.54 + 0.46 * s.pulse(), 0.41, 1.],
                false,
            );
        }
    }
    if p.fine {
        for r in w
            .calamities()
            .receipts()
            .rev()
            .take_while(|r| w.tick().saturating_sub(r.tick) < 5)
            .filter(|r| r.boss == a.id)
        {
            let ReceiptKind::PartBroken { part, .. } = r.kind else {
                continue;
            };
            let Some(q) = a.parts.iter().find(|q| q.id == part) else {
                continue;
            };
            let age = (w.tick() - r.tick) as f32;
            for i in 0..4 {
                let (dy, dx) = (i as f32 * 1.56 + 0.44).sin_cos();
                let d = 0.27 + 0.16 * age;
                p.cut(
                    F::SunStar,
                    FULL,
                    [q.world_x + dx * d, q.world_y + dy * d],
                    [0.5 - 0.08 * age; 2],
                    WHITE,
                    false,
                );
            }
            break;
        }
    }
}

pub(super) fn append(
    w: &World,
    sheet: &StudioAtlas,
    camera: Camera,
    pane: [u16; 2],
    progress: f32,
    pressure: u8,
    out: &mut Vec<Quad>,
) {
    let ceiling = MAX_FRAME_QUADS.saturating_sub(HUD);
    if w.calamities().encounters().is_empty() || out.len() >= ceiling {
        return;
    }
    let pitch = camera.pitch();
    let mut p = Brush {
        sheet,
        origin: camera.origin(pane),
        pane,
        pitch,
        frame: out,
        end: 0,
        fine: pitch >= 13. && pressure < 3,
    };
    for e in w.calamities().encounters() {
        let a = &e.boss;
        if a.action_state == Action::Defeated {
            continue;
        }
        let pose = Pose::new(a, w.seed(), progress);
        p.end = (p.frame.len() + PER_ACTOR).min(ceiling);
        if p.end - p.frame.len() < PER_ACTOR {
            let (key, card) = match e.kind {
                CalamityKind::Cindercoil => (F::Cindercoil, [0, 0, 18, 18]),
                CalamityKind::Flintskitter => (F::Flintskitter, [0, 0, 18, 16]),
            };
            p.cut(key, card, [a.x, a.y], [2.2; 2], WHITE, false);
            continue;
        }
        match e.kind {
            CalamityKind::Cindercoil => dragon(&mut p, a, &pose),
            CalamityKind::Flintskitter => skitter(&mut p, a, &pose),
        }
        signals(&mut p, w, e, &pose);
    }
    // Keep the existing pool of up to 48 shots in front of the body.
    p.end = ceiling;
    for q in w.calamities().projectiles() {
        let speed = q.vx.hypot(q.vy);
        if speed > 0.2 && p.fine {
            p.glint(
                [q.x - q.vx / speed * 0.42, q.y - q.vy / speed * 0.42],
                (q.radius * 1.9).clamp(0.24, 0.52),
                [1., 0.72, 0.34, 0.58],
            );
        }
        p.glint([q.x, q.y], (q.radius * 2.8).clamp(0.36, 0.78), WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        journal::{Command, Journal, Receipt},
        Preset,
    };

    fn scene() -> (World, Journal, StudioAtlas) {
        let args = (9181, Preset::Watershed, 64);
        let mut w = World::new_frontier(args.0, args.1, args.2).unwrap();
        let mut j = Journal::new_frontier(args.0, args.1, args.2).unwrap();
        for (kind, x, y) in [
            (CalamityKind::Cindercoil, 31, 33),
            (CalamityKind::Flintskitter, 27, 29),
        ] {
            let r = j.commit(&mut w, Command::Summon { kind, x, y }).unwrap();
            assert!(matches!(r, Receipt::Summoned(_)));
        }
        (w, j, StudioAtlas::bake(args.0).unwrap())
    }

    #[test]
    fn paired_rigs_track_real_charge_and_guard_loss_without_mutating_state() {
        let (mut w, mut j, sheet) = scene();
        let pane = [1024; 2];
        let camera = Camera::fit(w.side(), pane);
        let mut seen = [false; 4];
        for tick in 0..=90 {
            if tick != 0 {
                j.advance(&mut w).unwrap();
            }
            if matches!(tick,75..=79|86..=87) {
                let boss = &w.calamities().encounters()[usize::from(tick < 80)].boss;
                let guard = &boss.parts[1];
                if !guard.broken {
                    let cmd = Command::Ward {
                        id: boss.id,
                        x: guard.world_x.floor() as u16,
                        y: guard.world_y.floor() as u16,
                    };
                    j.commit(&mut w, cmd).unwrap();
                }
            }
            let e = w.calamities().encounters();
            for (i, actor) in e.iter().enumerate() {
                let pose = Pose::new(&actor.boss, w.seed(), 1.);
                seen[0] |= pose.charge > 0. && !pose.firing;
                seen[1] |= pose.firing;
                seen[2 + i] |= pose.stagger && actor.boss.parts[1].broken;
            }
            if !matches!(tick, 0 | 33 | 64 | 74 | 79 | 85 | 87 | 90) {
                continue;
            }
            let bytes = w.canonical_bytes().unwrap();
            let mut full = Vec::new();
            append(&w, &sheet, camera, pane, 1., 0, &mut full);
            let shots = w.calamities().projectiles().len();
            assert!(full.len() <= e.len() * PER_ACTOR + 2 * shots);
            assert!(full.len() > 25);
            let exposed = full.iter().filter(|q| q.tr == 1. && q.tg == 0.09).count();
            assert_eq!(exposed, e.iter().filter(|e| e.boss.parts[1].broken).count());
            let mut sparse = Vec::new();
            append(&w, &sheet, camera, pane, 0.5, 4, &mut sparse);
            assert!(sparse.len() < full.len());
            assert_eq!(bytes, w.canonical_bytes().unwrap());
        }
        assert!(seen.iter().all(|x| *x));
    }

    #[test]
    fn close_ups_clip_in_both_orientations_and_respect_the_hud_reserve() {
        let (w, _, atlas) = scene();
        for pane in [[360, 780], [780, 360]] {
            let mut camera = Camera::explore(w.side(), pane);
            camera.focus(w.side(), pane, [31, 33], Some(3.));
            let mut q = Vec::new();
            append(&w, &atlas, camera, pane, 1., 0, &mut q);
            assert!(!q.is_empty());
            for v in &q {
                assert!(
                    v.x0 >= 0.
                        && v.y0 >= 0.
                        && v.x1 <= f32::from(pane[0])
                        && v.y1 <= f32::from(pane[1])
                );
                assert!([v.u0, v.u1, v.v0, v.v1]
                    .into_iter()
                    .all(|s| (0. ..=1.).contains(&s)));
            }
            let limit = MAX_FRAME_QUADS - HUD;
            q.resize(limit - 1, q[0]);
            append(&w, &atlas, camera, pane, 1., 0, &mut q);
            assert_eq!(q.len(), limit);
            append(&w, &atlas, camera, pane, 1., 0, &mut q);
            assert_eq!(q.len(), limit);
        }
    }
}
