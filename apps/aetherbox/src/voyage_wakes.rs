// SPDX-License-Identifier: Apache-2.0
//! A short broken V crest and harbor-blue seam along the last actual voyage
//! movement. This layer never writes water or reserves cells in the simulation.
use crate::{
    view::{Camera, MAX_FRAME_QUADS},
    World,
};
use eidolith::{entropy::EntropyCell, lumen_aion::LumenQuadInstance};

const MIN_PITCH: f32 = 12.0;
const MAX_BOATS: usize = 3;
const PER_WAKE: usize = 8;
pub const MAX_QUADS: usize = MAX_BOATS * PER_WAKE;
type Tile = (u16, u16);

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct WakeStats {
    pub boats: usize,
    pub quads: usize,
}

#[derive(Clone, Copy, Debug)]
struct Movement {
    passenger: u32,
    from: Tile,
    to: Tile,
}

fn wet(c: EntropyCell) -> bool {
    // The real voyage owner's navigability threshold, but no artistic foam on
    // thin sea ice even where the actual hull may still pass.
    c.water_mu >= 160 && c.ice_mu == 0 && c.lava_mu == 0 && !c.burning
}

fn moves(span: Movement) -> bool {
    u32::from(span.from.0.abs_diff(span.to.0)) + u32::from(span.from.1.abs_diff(span.to.1)) == 1
}

#[derive(Clone, Copy)]
struct Pigment {
    top: [f32; 4],
    base: [f32; 4],
}

fn stitch(
    center: [f32; 2],
    half: [f32; 2],
    bounds: [f32; 4],
    pigment: Pigment,
) -> Option<LumenQuadInstance> {
    let x0 = (center[0] - half[0]).max(bounds[0]);
    let y0 = (center[1] - half[1]).max(bounds[1]);
    let x1 = (center[0] + half[0]).min(bounds[2]);
    let y1 = (center[1] + half[1]).min(bounds[3]);
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let sample = |y: f32| {
        let p = ((y - center[1] + half[1]) / (2.0 * half[1])).clamp(0.0, 1.0);
        std::array::from_fn(|i| pigment.top[i] + p * (pigment.base[i] - pigment.top[i]))
    };
    let [tr, tg, tb, ta] = sample(y0);
    let [br, bg, bb, ba] = sample(y1);
    Some(LumenQuadInstance {
        x0,
        y0,
        x1,
        y1,
        u0: 0.0,
        v0: 0.0,
        u1: 0.0,
        v1: 0.0,
        tr,
        tg,
        tb,
        ta,
        br,
        bg,
        bb,
        ba,
        flags: 0,
    })
}

fn water_clip(span: Movement, origin: [f32; 2], pitch: f32, pane: [u16; 2]) -> [f32; 4] {
    [
        (origin[0] + f32::from(span.from.0.min(span.to.0)) * pitch).max(0.0),
        (origin[1] + f32::from(span.from.1.min(span.to.1)) * pitch).max(0.0),
        (origin[0] + (f32::from(span.from.0.max(span.to.0)) + 1.0) * pitch).min(f32::from(pane[0])),
        (origin[1] + (f32::from(span.from.1.max(span.to.1)) + 1.0) * pitch).min(f32::from(pane[1])),
    ]
}

fn sculpt(
    span: Movement,
    origin: [f32; 2],
    pitch: f32,
    clip: [f32; 4],
    progress: f32,
) -> [Option<LumenQuadInstance>; PER_WAKE] {
    let d = [
        f32::from(span.to.0) - f32::from(span.from.0),
        f32::from(span.to.1) - f32::from(span.from.1),
    ];
    let side = [-d[1], d[0]];
    // Hull sprite feet are at y+.95; this art sits on its lower wake.
    let anchor = [
        origin[0] + (f32::from(span.from.0) + 0.50) * pitch,
        origin[1] + (f32::from(span.from.1) + 0.66) * pitch,
    ];
    let flow = 0.65 + 0.35 * (4.0 * progress * (1.0 - progress));
    let thin = (pitch * 0.021).clamp(0.58, 3.40) / pitch;
    let put = |(back, cross, a, b): (f32, f32, f32, f32), pigment| {
        let center = std::array::from_fn(|i| {
            anchor[i] + pitch * (d[i] * (progress - back) + side[i] * cross)
        });
        let half = std::array::from_fn(|i| pitch * (d[i].abs() * a + side[i].abs() * b));
        stitch(center, half, clip, pigment)
    };
    let mut q = [None; PER_WAKE];
    // Undertow before lighter crests. Two small strokes, never a full cell.
    q[0] = put(
        (0.47, 0.0, 0.156, thin * 1.28),
        Pigment {
            top: [0.137, 0.433, 0.523, 0.23 * flow],
            base: [0.10, 0.34, 0.43, 0.09 * flow],
        },
    );
    q[1] = put(
        (0.29, 0.0, 0.067, thin * 0.72),
        Pigment {
            top: [0.52, 0.78, 0.78, 0.32 * flow],
            base: [0.35, 0.59, 0.64, 0.12 * flow],
        },
    );
    for i in 0..3 {
        let f = i as f32;
        let separation = 0.124 + 0.071 * f + 0.032 * progress;
        let power = (0.94 - 0.095 * f) * flow;
        let tail = 0.48 + f * 0.16 + 0.19 * progress;
        for j in 0..2 {
            let cross = if j == 0 { separation } else { -separation };
            q[2 + i * 2 + j] = put(
                (tail, cross, 0.102 - 0.012 * f, thin),
                Pigment {
                    top: [0.84, 1., 0.96, power],
                    base: [0.43, 0.89, 1., power * 0.71],
                },
            );
        }
    }
    q
}

fn emit(
    camera: Camera,
    pane: [u16; 2],
    progress: f32,
    movement: impl IntoIterator<Item = Movement>,
    mut sample: impl FnMut(u16, u16) -> Option<EntropyCell>,
    out: &mut Vec<LumenQuadInstance>,
) -> WakeStats {
    let mut result = WakeStats::default();
    let budget = MAX_FRAME_QUADS.saturating_sub(out.len()).min(MAX_QUADS);
    let pitch = camera.pitch();
    if pane.contains(&0) || pitch < MIN_PITCH || !progress.is_finite() || budget == 0 {
        return result;
    }
    let origin = camera.origin(pane);
    let progress = progress.clamp(0.0, 1.0);
    let mut spots: Vec<_> = movement
        .into_iter()
        .take(MAX_BOATS)
        .filter(|span| moves(*span))
        .collect();
    spots.sort_unstable_by_key(|span| (span.to.1, span.to.0, span.passenger));
    for span in spots {
        let clip = water_clip(span, origin, pitch, pane);
        if clip[0] >= clip[2]
            || clip[1] >= clip[3]
            || !sample(span.from.0, span.from.1).is_some_and(wet)
            || !sample(span.to.0, span.to.1).is_some_and(wet)
        {
            continue;
        }
        let pieces = sculpt(span, origin, pitch, clip, progress);
        let n = pieces.iter().flatten().count();
        if n == 0 {
            continue;
        }
        if n > budget.saturating_sub(result.quads) {
            break;
        }
        result.boats += 1;
        result.quads += n;
        out.extend(pieces.into_iter().flatten());
    }
    result
}

/// Only currently owned voyages and corresponding World observations qualify.
/// Stops automatically on arrival, first launch, dry land, pause-with-no-move,
/// or other media/position discontinuity. No additional tracked state.
pub fn append(
    state: &World,
    camera: Camera,
    pane: [u16; 2],
    progress: f32,
    out: &mut Vec<LumenQuadInstance>,
) -> WakeStats {
    if state.tick() == 0 {
        return WakeStats::default();
    }
    let movements = state.civilizations().voyages().iter().filter_map(|voyage| {
        Some(Movement {
            passenger: voyage.passenger,
            from: state.previous_boat_tile(voyage.passenger)?,
            to: voyage.position,
        })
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
    fn water() -> EntropyCell {
        EntropyCell {
            water_mu: 320,
            ..Default::default()
        }
    }
    fn step() -> Movement {
        Movement {
            passenger: 1,
            from: (8, 8),
            to: (9, 8),
        }
    }
    #[test]
    fn visible_wake_spreads_only_in_latest_wet_cell_pair() {
        let pane = [384, 384];
        let camera = Camera::fit(16, pane);
        let s = step();
        let mut q = Vec::new();
        assert_eq!(
            emit(camera, pane, 1.0, [s], |_, _| Some(water()), &mut q),
            WakeStats { boats: 1, quads: 8 }
        );
        assert!(q.iter().all(|m| m.flags == 0
            && m.x0 >= 192.0
            && m.x1 <= 240.0
            && m.y0 >= 192.0
            && m.y1 <= 216.0));
        assert!(q[6].x1 < q[2].x0 && q[6].y0 > q[2].y1);
        let mut transposed = Vec::new();
        emit(
            camera,
            pane,
            1.0,
            [Movement { to: (8, 9), ..s }],
            |_, _| Some(water()),
            &mut transposed,
        );
        assert!(transposed[6].y1 < transposed[2].y0 && transposed[6].x1 < transposed[2].x1);
    }

    #[test]
    fn missing_stationary_nonwet_or_frozen_seams_omit_whole_emitter() {
        let pane = [384, 384];
        let c = Camera::fit(16, pane);
        let mut q = Vec::new();
        let s = step();
        let idle = Movement { to: s.from, ..s };
        let snap = Movement { to: (10, 8), ..s };
        let frozen = EntropyCell {
            ice_mu: 1,
            ..water()
        };
        let land = EntropyCell {
            water_mu: 0,
            ..water()
        };
        assert_eq!(
            emit(c, pane, 1.0, [idle, snap], |_, _| Some(water()), &mut q).quads,
            0
        );
        for medium in [None, Some(land), Some(frozen)] {
            assert_eq!(
                emit(
                    c,
                    pane,
                    1.0,
                    [s],
                    |x, _| if x == 8 { Some(water()) } else { medium },
                    &mut q
                )
                .quads,
                0
            );
        }
        assert_eq!(
            emit(
                c,
                pane,
                1.0,
                (0..6).map(|passenger| Movement { passenger, ..s }),
                |_, _| Some(water()),
                &mut q
            )
            .quads,
            MAX_QUADS
        );
        let mut crowded = vec![q[0]; MAX_FRAME_QUADS - 1];
        assert_eq!(
            emit(c, pane, 1.0, [s], |_, _| Some(water()), &mut crowded).quads,
            0
        );
    }
    #[test]
    fn viewport_modes_preserve_a_strict_wet_footprint_and_cull_far_out() {
        for pane in [[192, 384], [1536, 864]] {
            let camera = Camera::fit(16, pane);
            let s = step();
            let clip = water_clip(s, camera.origin(pane), camera.pitch(), pane);
            let mut q = Vec::new();
            assert_eq!(
                emit(camera, pane, 0.35, [s], |_, _| Some(water()), &mut q).quads,
                8
            );
            assert!(q
                .iter()
                .all(|m| m.x0 >= clip[0] && m.y0 >= clip[1] && m.x1 <= clip[2] && m.y1 <= clip[3]));
        }
        let mut q = Vec::new();
        assert_eq!(
            emit(
                Camera::fit(128, [512, 512]),
                [512, 512],
                1.0,
                [step()],
                |_, _| Some(water()),
                &mut q
            )
            .quads,
            0
        );
    }
}
