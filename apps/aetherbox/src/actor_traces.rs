// SPDX-License-Identifier: Apache-2.0
//! Short, presentation-only wildlife trail accents from the latest real move.
//! The environmental grid is read, never edited, and no trail survives a tick.
use crate::{
    bestiary::{Kind, MAX_INDIVIDUALS},
    view::{Camera, MAX_FRAME_QUADS},
    World,
};
use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    lumen_aion::LumenQuadInstance,
};

const MIN_PITCH: f32 = 12.0;
pub const MAX_QUADS: usize = 48;
type Tile = (u16, u16);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TraceStats {
    pub wakes: usize,
    pub dust: usize,
    pub quads: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Media {
    Wake,
    Dust,
}

#[derive(Clone, Copy)]
struct Move {
    id: u64,
    kind: Kind,
    from: Tile,
    to: Tile,
}

fn safe(c: EntropyCell) -> bool {
    c.material.is_solid() && c.ice_mu == 0 && c.lava_mu == 0 && !c.burning
}

fn classify(actor: Move, get: &mut impl FnMut(u16, u16) -> Option<EntropyCell>) -> Option<Media> {
    if u32::from(actor.from.0.abs_diff(actor.to.0)) + u32::from(actor.from.1.abs_diff(actor.to.1))
        != 1
    {
        return None;
    }
    if actor.kind == Kind::AetherDrift {
        return None;
    }
    let a = get(actor.from.0, actor.from.1)?;
    let b = get(actor.to.0, actor.to.1)?;
    if !safe(a) || !safe(b) {
        return None;
    }
    if actor.kind == Kind::AbyssShoal {
        return (a.water_mu >= 180 && b.water_mu >= 180).then_some(Media::Wake);
    }
    let dry_sand = |c: EntropyCell| {
        c.material == EntropyMaterial::Sand
            && c.water_mu == 0
            && c.soil_moisture_mu < 280
            && c.vegetation_mu < 120
    };
    (dry_sand(a) && dry_sand(b)).then_some(Media::Dust)
}

fn quad(
    center: [f32; 2],
    half: [f32; 2],
    pane: [u16; 2],
    [r, g, b]: [f32; 3],
    alpha: f32,
) -> Option<LumenQuadInstance> {
    let lo = [
        (center[0] - half[0]).max(0.0),
        (center[1] - half[1]).max(0.0),
    ];
    let hi = [
        (center[0] + half[0]).min(f32::from(pane[0])),
        (center[1] + half[1]).min(f32::from(pane[1])),
    ];
    if hi[0] <= lo[0] || hi[1] <= lo[1] {
        return None;
    }
    let v = |y: f32| ((y - center[1] + half[1]) / (2.0 * half[1])).clamp(0.0, 1.0);
    Some(LumenQuadInstance {
        x0: lo[0],
        y0: lo[1],
        x1: hi[0],
        y1: hi[1],
        u0: 0.0,
        v0: 0.0,
        u1: 0.0,
        v1: 0.0,
        tr: r,
        tg: g,
        tb: b,
        ta: alpha * (1.0 - 0.66 * v(lo[1])),
        br: r * 0.83,
        bg: g * 0.86,
        bb: b * 0.92,
        ba: alpha * (1.0 - 0.66 * v(hi[1])),
        flags: 0,
    })
}

fn create(
    actor: Move,
    medium: Media,
    origin: [f32; 2],
    pitch: f32,
    pane: [u16; 2],
    phase: f32,
) -> [Option<LumenQuadInstance>; 3] {
    let from = [f32::from(actor.from.0) + 0.5, f32::from(actor.from.1) + 0.5];
    let forward = [
        f32::from(actor.to.0) - f32::from(actor.from.0),
        f32::from(actor.to.1) - f32::from(actor.from.1),
    ];
    let normal = [-forward[1], forward[0]];
    let eased = phase * phase * (3.0 - 2.0 * phase);
    let envelope = 0.26 + 0.72 * (4.0 * phase * (1.0 - phase));
    // Shapes are centered on the swept segment or contact patch within its
    // endpoints. No sampled wake extends into a third, unverified tile.
    let (inks, marks) = match medium {
        Media::Wake => (
            [[0.52, 0.80, 0.81], [0.40, 0.72, 0.76], [0.40, 0.72, 0.76]],
            [
                (
                    [0.08 + 0.53 * eased, 0.0],
                    [0.024, 0.26 + 0.045 * eased],
                    0.43,
                ),
                ([0.03 + 0.36 * eased, -0.16], [0.021, 0.092], 0.30),
                ([0.03 + 0.36 * eased, 0.16], [0.021, 0.092], 0.30),
            ],
        ),
        Media::Dust => (
            [[0.74, 0.59, 0.37], [0.82, 0.67, 0.45], [0.68, 0.53, 0.36]],
            [
                ([0.13 + 0.47 * eased, 0.0], [0.088, 0.044], 0.34),
                ([0.06 + 0.25 * eased, -0.095], [0.052, 0.042], 0.27),
                ([0.03 + 0.26 * eased, 0.089], [0.047, 0.032], 0.24),
            ],
        ),
    };
    std::array::from_fn(|i| {
        let ([along, cross], [half_a, half_b], alpha) = marks[i];
        let center = std::array::from_fn(|a| {
            origin[a] + (from[a] + forward[a] * along + normal[a] * cross) * pitch
        });
        let half =
            std::array::from_fn(|a| (forward[a].abs() * half_a + normal[a].abs() * half_b) * pitch);
        quad(center, half, pane, inks[i], alpha * envelope)
    })
}

fn visible(actor: Move, origin: [f32; 2], pitch: f32, pane: [u16; 2]) -> bool {
    let a = [actor.from.0.min(actor.to.0), actor.from.1.min(actor.to.1)];
    let b = [actor.from.0.max(actor.to.0), actor.from.1.max(actor.to.1)];
    (0..2).all(|i| {
        origin[i] + f32::from(a[i]) * pitch < f32::from(pane[i])
            && origin[i] + (f32::from(b[i]) + 1.0) * pitch > 0.0
    })
}

fn emit(
    camera: Camera,
    pane: [u16; 2],
    progress: f32,
    movements: impl IntoIterator<Item = Move>,
    mut get: impl FnMut(u16, u16) -> Option<EntropyCell>,
    out: &mut Vec<LumenQuadInstance>,
) -> TraceStats {
    let mut result = TraceStats::default();
    let pitch = camera.pitch();
    let limit = MAX_FRAME_QUADS.saturating_sub(out.len()).min(MAX_QUADS);
    if limit < 3 || pane.contains(&0) || pitch < MIN_PITCH || !progress.is_finite() {
        return result;
    }
    let progress = progress.clamp(0.0, 1.0);
    let origin = camera.origin(pane);
    let mut candidates: Vec<_> = movements
        .into_iter()
        .take(MAX_INDIVIDUALS)
        .filter(|actor| visible(*actor, origin, pitch, pane))
        .filter_map(|actor| classify(actor, &mut get).map(|medium| (medium, actor)))
        .collect();
    candidates.sort_unstable_by_key(|(medium, actor)| (*medium, actor.id));
    for (medium, actor) in candidates {
        let shapes = create(actor, medium, origin, pitch, pane, progress);
        let count = shapes.iter().flatten().count();
        if count == 0 {
            continue;
        }
        if count > limit.saturating_sub(result.quads) {
            break;
        }
        match medium {
            Media::Wake => result.wakes += 1,
            Media::Dust => result.dust += 1,
        }
        result.quads += count;
        out.extend(shapes.into_iter().flatten());
    }
    result
}

/// Add only the reference walk/swim roster. Render scheduling may mute the
/// entire layer based on AEGIS pressure or disabled cosmetic effects.
pub fn append(
    state: &World,
    camera: Camera,
    pane: [u16; 2],
    progress: f32,
    out: &mut Vec<LumenQuadInstance>,
) -> TraceStats {
    if state.tick() == 0 {
        return TraceStats::default();
    }
    let movements = state.bestiary().individuals().filter_map(|actor| {
        Some(Move {
            id: actor.id,
            kind: actor.kind,
            from: state.animal_previous_tile(actor.id)?,
            to: (actor.x, actor.y),
        })
        .filter(|m| m.from != m.to && actor.health > 0)
    });
    emit(
        camera,
        pane,
        progress,
        movements,
        |x, y| state.cell(x, y),
        out,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bestiary::Bestiary;

    fn sand() -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Sand,
            temp_d10: 150,
            ..Default::default()
        }
    }
    fn water() -> EntropyCell {
        EntropyCell {
            water_mu: 360,
            ..sand()
        }
    }

    #[test]
    fn genuine_bestiary_move_creates_wake_then_dry_or_ice_ablates_it() {
        let mut b = Bestiary::new(4507, 32);
        let id = b.spawn(Kind::AbyssShoal, 14, 14, water()).unwrap();
        let movement = (1..=64)
            .find_map(|t| {
                let actor = b.get(id)?;
                let from = (actor.x, actor.y);
                b.step(t, |_, _| Some(water()));
                let actor = b.get(id)?;
                let to = (actor.x, actor.y);
                (from != to).then_some(Move {
                    id,
                    kind: actor.kind,
                    from,
                    to,
                })
            })
            .expect("the real reference swimmer moves on this wet fixture");
        let pane = [512, 512];
        let c = Camera::fit(32, pane);
        let mut q = Vec::new();
        let result = emit(c, pane, 0.5, [movement], |_, _| Some(water()), &mut q);
        assert_eq!(
            result,
            TraceStats {
                wakes: 1,
                dust: 0,
                quads: 3
            }
        );
        let mut faded = Vec::new();
        emit(c, pane, 1.0, [movement], |_, _| Some(water()), &mut faded);
        assert!(q.iter().zip(&faded).all(|(a, b)| a.ta > b.ta));
        let original = q.clone();
        let cold = EntropyCell {
            ice_mu: 1,
            ..water()
        };
        assert_eq!(
            emit(c, pane, 0.5, [movement], |_, _| Some(cold), &mut q).quads,
            0
        );
        assert_eq!(
            emit(c, pane, 0.5, [movement], |_, _| Some(sand()), &mut q).quads,
            0
        );
        assert_eq!(q, original);
    }

    #[test]
    fn only_sand_contact_and_short_local_moves_receive_bounded_sorted_traces() {
        let pane = [384, 384];
        let c = Camera::fit(32, pane);
        let dust = Move {
            id: 2,
            kind: Kind::VerdantStag,
            from: (15, 15),
            to: (16, 15),
        };
        let wake = Move {
            id: 1,
            kind: Kind::AbyssShoal,
            from: (18, 15),
            to: (18, 16),
        };
        let idle = Move {
            to: dust.from,
            ..dust
        };
        let teleport = Move {
            to: (22, 15),
            ..dust
        };
        let float = Move {
            kind: Kind::AetherDrift,
            ..dust
        };
        let sample = |x, _| Some(if x >= 18 { water() } else { sand() });
        let mut q = Vec::new();
        let s = emit(
            c,
            pane,
            0.5,
            [dust, wake, idle, teleport, float],
            sample,
            &mut q,
        );
        assert_eq!(
            s,
            TraceStats {
                wakes: 1,
                dust: 1,
                quads: 6
            }
        );
        assert!(q
            .iter()
            .all(|v| v.flags == 0 && v.x0 >= 0.0 && v.x1 <= 384.0));
        let mut ordered = Vec::new();
        emit(c, pane, 0.5, [wake, dust], sample, &mut ordered);
        assert_eq!(q, ordered);
        let flooded = EntropyCell {
            water_mu: 1,
            ..sand()
        };
        assert_eq!(
            emit(c, pane, 0.5, [dust], |_, _| Some(flooded), &mut q).quads,
            0
        );
        let mut saturated = Vec::new();
        let all = (0..96).map(|id| Move { id, ..dust });
        assert_eq!(
            emit(c, pane, 0.5, all, sample, &mut saturated).quads,
            MAX_QUADS
        );
        assert_eq!(
            emit(Camera::fit(64, pane), pane, 0.5, [dust], sample, &mut q).quads,
            0
        );
    }
}
