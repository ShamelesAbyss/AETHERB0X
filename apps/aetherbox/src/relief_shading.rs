// SPDX-License-Identifier: Apache-2.0
//! Far-view relief marks on real ENTROPY edges. All geometry is an optical
//! overlay inside actual source/receiver tiles, never a new height or media.
use crate::view::{Camera, MAX_FRAME_QUADS};
use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    lumen_aion::LumenQuadInstance,
};

pub const MAX_QUADS: usize = 96;
const MIN_PITCH: f32 = 2.0;
const NEAR_PITCH: f32 = 12.0;
const MAX_SCAN_AXIS: u16 = 48;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ReliefStats {
    pub samples: usize,
    pub cliffs: usize,
    pub banks: usize,
    pub quads: usize,
}

#[derive(Clone, Copy, Debug)]
struct Edge {
    x: u16,
    y: u16,
    axis: usize,
    downhill: f32,
    drop: u16,
    coast: bool,
    hash: u32,
}

fn safe(c: EntropyCell) -> bool {
    c.material.is_solid() && !c.burning && c.lava_mu == 0 && c.ice_mu == 0
}

fn rock(c: EntropyCell) -> bool {
    matches!(
        c.material,
        EntropyMaterial::Stone
            | EntropyMaterial::Bedrock
            | EntropyMaterial::FirebreakStone
            | EntropyMaterial::Rubble
    )
}

fn edge(x: u16, y: u16, axis: usize, a: EntropyCell, b: EntropyCell) -> Option<Edge> {
    if !safe(a) || !safe(b) || a.elevation_cm == b.elevation_cm {
        return None;
    }
    let (high, low, downhill) = if a.elevation_cm > b.elevation_cm {
        (a, b, 1.0)
    } else {
        (b, a, -1.0)
    };
    if high.water_mu != 0 {
        return None;
    }
    let drop = high.elevation_cm.saturating_sub(low.elevation_cm);
    let coast = low.water_mu > 0;
    if coast {
        // Land lip only; the near-zoom shoreline pass owns water foam. Small
        // isolated films and puddles aren't stylized as chasms.
        if low.water_mu < 35 || drop < 3 {
            return None;
        }
    } else if drop < if rock(high) { 8 } else { 13 } {
        return None;
    }
    let hash = (u32::from(x).wrapping_mul(0x9e37_79b1)
        ^ u32::from(y).wrapping_mul(0x85eb_ca77)
        ^ (axis as u32).wrapping_mul(0xc2b2_ae35))
    .rotate_left(13);
    Some(Edge {
        x,
        y,
        axis,
        downhill,
        drop: drop.min(59) as u16,
        coast,
        hash,
    })
}

fn strip(
    e: Edge,
    [origin_x, origin_y]: [f32; 2],
    pitch: f32,
    pane: [u16; 2],
    normal: [f32; 2],
    rgb: [f32; 3],
    opacity: f32,
) -> Option<LumenQuadInstance> {
    let plane = [
        origin_x + f32::from(e.x) * pitch,
        origin_y + f32::from(e.y) * pitch,
    ];
    let tangent = 1 - e.axis;
    let boundary = plane[e.axis] + pitch;
    let p = normal.map(|offset| boundary + e.downhill * pitch * offset);
    let mut a = plane;
    let mut b = plane;
    a[e.axis] = p[0].min(p[1]);
    b[e.axis] = p[0].max(p[1]);
    a[tangent] += 0.08 * pitch;
    b[tangent] += 0.92 * pitch;
    let raw_a = a;
    let raw_b = b;
    for i in 0..2 {
        a[i] = a[i].max(0.0);
        b[i] = b[i].min(f32::from(pane[i]));
    }
    if a[0] >= b[0] || a[1] >= b[1] {
        return None;
    }
    let [tr, tg, tb] = rgb;
    let alpha = |y: f32| {
        if e.axis == 0 {
            opacity
        } else {
            let border_at_top = (boundary - raw_a[1]).abs() < (boundary - raw_b[1]).abs();
            let t = (y - raw_a[1]) / (raw_b[1] - raw_a[1]);
            opacity * (0.40 + 0.60 * if border_at_top { 1.0 - t } else { t })
        }
    };
    Some(LumenQuadInstance {
        x0: a[0],
        y0: a[1],
        x1: b[0],
        y1: b[1],
        u0: 0.0,
        v0: 0.0,
        u1: 0.0,
        v1: 0.0,
        tr,
        tg,
        tb,
        ta: alpha(a[1]),
        br: tr,
        bg: tg,
        bb: tb,
        ba: alpha(b[1]),
        flags: 0,
    })
}

/// Append after terrain and before actors, using only a bounded, world-aligned
/// view-local subset of true adjacent edges. The canvas fallback is unmodified.
pub fn append(
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    frame_limit: usize,
    mut sample: impl FnMut(u16, u16) -> Option<EntropyCell>,
    out: &mut Vec<LumenQuadInstance>,
) -> ReliefStats {
    let mut stats = ReliefStats::default();
    let start = out.len();
    let capacity = frame_limit
        .min(MAX_FRAME_QUADS)
        .saturating_sub(start)
        .min(MAX_QUADS);
    let pitch = camera.pitch();
    if side == 0 || pane.contains(&0) || capacity == 0 || !(MIN_PITCH..NEAR_PITCH).contains(&pitch)
    {
        return stats;
    }
    let origin = camera.origin(pane);
    let axis = |i: usize| {
        let lo = (-origin[i] / pitch).floor().clamp(0.0, f32::from(side)) as u16;
        let hi = ((f32::from(pane[i]) - origin[i]) / pitch)
            .ceil()
            .clamp(0.0, f32::from(side)) as u16;
        (lo.saturating_sub(1), hi)
    };
    let (left, right) = axis(0);
    let (top, bottom) = axis(1);
    // LOD is based on the whole map, not the currently visible window, so pan
    // cannot flip the scan lattice. Staggered rows don't brighten a checkerboard.
    let stride = side / MAX_SCAN_AXIS + u16::from(side % MAX_SCAN_AXIS != 0);
    let mut candidates = Vec::new();
    for y in (top / stride * stride..bottom).step_by(usize::from(stride)) {
        let offset = (y / stride) % stride;
        let x_start = (left / stride * stride).saturating_add(offset);
        for x in (x_start..right).step_by(usize::from(stride)) {
            stats.samples += 1;
            let Some(a) = sample(x, y) else { continue };
            if !safe(a) {
                continue;
            }
            for (i, n) in [(0, (x + 1, y)), (1, (x, y + 1))] {
                if n.0 >= side || n.1 >= side {
                    continue;
                }
                stats.samples += 1;
                if let Some(candidate) = sample(n.0, n.1).and_then(|b| edge(x, y, i, a, b)) {
                    candidates.push(candidate);
                }
            }
        }
    }
    // Strong silhouettes survive first; deterministic tie-break decorrelates
    // them from scan order. The coast score stays low relative to real relief.
    candidates.sort_unstable_by_key(|e| {
        (
            std::cmp::Reverse(if e.coast { e.drop.min(8) } else { e.drop }),
            e.hash,
            e.y,
            e.x,
            e.axis,
        )
    });
    let fade = ((NEAR_PITCH - pitch) / 3.0).clamp(0.0, 1.0);
    for e in candidates {
        // Sun from NW: east- and south-descending faces are the lee.
        let lee = e.downhill > 0.0;
        let strength = (0.58 + f32::from(e.drop) * 0.018).min(1.0) * fade;
        let opacity = if e.coast {
            0.18
        } else if lee {
            0.29
        } else {
            0.22
        } * strength;
        let main = if e.coast {
            strip(
                e,
                origin,
                pitch,
                pane,
                [-0.34, 0.0],
                [0.45, 0.36, 0.24],
                opacity,
            )
        } else if lee {
            strip(
                e,
                origin,
                pitch,
                pane,
                [0.0, 0.32],
                [0.085, 0.12, 0.132],
                opacity,
            )
        } else {
            strip(
                e,
                origin,
                pitch,
                pane,
                [-0.27, 0.0],
                [0.73, 0.67, 0.48],
                opacity,
            )
        };
        let Some(main) = main else { continue };
        if out.len() - start == capacity {
            break;
        }
        out.push(main);
        if e.coast {
            stats.banks += 1;
        } else {
            stats.cliffs += 1;
        }
    }
    stats.quads = out.len() - start;
    stats
}

#[cfg(test)]
mod tests {
    use super::*;

    fn soil(height: i32) -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            elevation_cm: height,
            ..Default::default()
        }
    }

    #[test]
    fn real_drop_and_real_shore_have_distinct_media_guards() {
        let high = soil(21);
        let low = soil(2);
        assert!(!edge(0, 0, 1, high, low).unwrap().coast);
        assert_eq!(edge(0, 0, 1, low, high).unwrap().downhill, -1.0);
        let mut wet = low;
        wet.water_mu = 42;
        assert!(edge(0, 0, 0, high, wet).unwrap().coast);
        let camera = Camera::fit(24, [144, 144]);
        let e = edge(3, 2, 0, high, wet).unwrap();
        let q = strip(
            e,
            camera.origin([144, 144]),
            6.0,
            [144, 144],
            [-0.34, 0.0],
            [0.4; 3],
            0.2,
        )
        .unwrap();
        assert!(q.x0 >= 18.0 && q.x1 == 24.0);
        assert!(edge(0, 0, 0, wet, soil(-7)).is_none());
        wet.ice_mu = 3;
        assert!(edge(0, 0, 0, high, wet).is_none());
        wet = low;
        wet.lava_mu = 1;
        assert!(edge(0, 0, 0, high, wet).is_none());
        assert!(edge(0, 0, 0, high, soil(20)).is_none());
    }

    #[test]
    fn fit_relief_is_bounded_deterministic_and_culls_before_close_shorecraft() {
        let pane = [384, 320];
        let camera = Camera::fit(128, pane); // 2.5 pixels/tile, real folded-map fit
        let sample = |x: u16, y: u16| Some(soil(if (x + y) % 2 == 0 { 48 } else { 4 }));
        let mut a = Vec::new();
        let stats = append(128, camera, pane, usize::MAX, sample, &mut a);
        assert_eq!(stats.quads, MAX_QUADS);
        assert!(stats.samples <= 3 * usize::from(MAX_SCAN_AXIS).pow(2));
        assert!(a.iter().all(|q| q.flags == 0
            && q.x0 >= 32.0
            && q.x1 <= 352.0
            && q.y0 >= 0.0
            && q.y1 <= 320.0));
        let mut b = Vec::new();
        assert_eq!(append(128, camera, pane, usize::MAX, sample, &mut b), stats);
        assert_eq!(a, b);
        assert_eq!(
            append(128, camera, pane, MAX_QUADS, sample, &mut b).samples,
            0
        );
        assert_eq!(
            append(
                16,
                Camera::fit(16, [384, 384]),
                [384, 384],
                usize::MAX,
                sample,
                &mut b
            )
            .samples,
            0
        );
    }
}
