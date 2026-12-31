// SPDX-License-Identifier: Apache-2.0
//! Original low-opacity cloud shadows projected from actual live skyfronts.
//! Solid Vulkan instances only; a presentation effect, not an ENTROPY edit.
use crate::{
    powers::Direction,
    skyfronts::{FrontKind, Skyfronts},
    view::{Camera, MAX_FRAME_QUADS},
};
use eidolith::lumen_aion::LumenQuadInstance;

pub const MAX_SHADOW_QUADS: usize = 5 * crate::skyfronts::MAX_FRONTS;
const MIN_PITCH: f32 = 2.0;

// Five adjoining rows of one scalloped shadow, geometrically disjoint. Vertex
// alpha interleaves at row boundaries; edge width is softened via lower opacity.
const PROFILES: [(f32, f32, f32, f32); 5] = [
    (0.58, 0.05, 0.00, 0.49),
    (0.88, -0.07, 0.42, 0.84),
    (1.00, -0.04, 0.74, 1.00),
    (0.92, 0.04, 0.83, 0.48),
    (0.63, 0.17, 0.41, 0.00),
];

pub fn append(
    fronts: &Skyfronts,
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    progress: f32,
    out: &mut Vec<LumenQuadInstance>,
) -> usize {
    let pitch = camera.pitch();
    if side == 0 || fronts.fronts().is_empty() || pane.contains(&0) || pitch < MIN_PITCH {
        return 0;
    }
    let origin = camera.origin(pane);
    let world_edge = f32::from(side) * pitch;
    let clip = [
        origin[0].max(0.0),
        origin[1].max(0.0),
        (origin[0] + world_edge).min(f32::from(pane[0])),
        (origin[1] + world_edge).min(f32::from(pane[1])),
    ];
    if clip[2] <= clip[0] || clip[3] <= clip[1] {
        return 0;
    }

    let start = out.len();
    let limit = MAX_FRAME_QUADS.min(start.saturating_add(MAX_SHADOW_QUADS));
    let p = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        1.0
    };
    // Drift is sub-tile and decorative. It never paints the upcoming storm
    // footprint, and progress=1 is exactly the authoritative tile anchor.
    let lag = 0.30 * (1.0 - p * p * (3.0 - 2.0 * p));
    for front in fronts.fronts() {
        // A near-full packet omits the whole effect rather than drawing a visibly
        // sliced cloud. Tiny offscreen shapes don't consume the frame budget.
        if limit.saturating_sub(out.len()) < PROFILES.len() {
            break;
        }
        let [dx, dy] = match front.direction {
            Direction::North => [0.0, -1.0],
            Direction::East => [1.0, 0.0],
            Direction::South => [0.0, 1.0],
            Direction::West => [-1.0, 0.0],
        };
        let (x, y) = front.center;
        let center = [
            origin[0] + (f32::from(x) + 0.89 - dx * lag) * pitch,
            origin[1] + (f32::from(y) + 0.93 - dy * lag) * pitch,
        ];
        let spread = f32::from(front.half_width);
        // The projected shape is broad along the strip that actually receives
        // the rain/chill, and narrower parallel to propagation.
        let spread_x = if dx == 0.0 {
            0.95 + 0.43 * spread
        } else {
            0.92 + 0.12 * spread
        };
        let spread_y = if dy == 0.0 {
            0.49 + 0.36 * spread
        } else {
            0.56 + 0.08 * spread
        };
        let radius_x = pitch * spread_x;
        let radius_y = pitch * spread_y;
        let row_height = radius_y * 0.40;
        let top = center[1] - radius_y;
        let (ink, opacity) = match front.kind {
            FrontKind::Rain => ([0.052, 0.073, 0.104], 0.24),
            FrontKind::Snow => ([0.113, 0.164, 0.235], 0.20),
        };
        for (row, &(width, skew, alpha_top, alpha_bottom)) in PROFILES.iter().enumerate() {
            let middle = center[0] + skew * radius_x;
            let half = radius_x * width;
            let y0 = top + row as f32 * row_height;
            let y1 = top + (row + 1) as f32 * row_height;
            let l = (middle - half).max(clip[0]);
            let r = (middle + half).min(clip[2]);
            let t = y0.max(clip[1]);
            let b = y1.min(clip[3]);
            if r <= l || b <= t {
                continue;
            }
            let alpha =
                |at| opacity * (alpha_top + (alpha_bottom - alpha_top) * ((at - y0) / (y1 - y0)));
            let [tr, tg, tb] = ink;
            out.push(LumenQuadInstance {
                x0: l,
                y0: t,
                x1: r,
                y1: b,
                u0: 0.0,
                v0: 0.0,
                u1: 0.0,
                v1: 0.0,
                tr,
                tg,
                tb,
                ta: alpha(t),
                br: tr,
                bg: tg,
                bb: tb,
                ba: alpha(b),
                flags: 0,
            });
        }
    }
    out.len() - start
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::skyfronts::FrontSpec;

    fn fronts(x: u16, y: u16, kind: FrontKind, direction: Direction) -> Skyfronts {
        let mut f = Skyfronts::new(64).unwrap();
        f.cast(FrontSpec {
            x,
            y,
            kind,
            direction,
            half_width: 2,
            steps: 5,
        })
        .unwrap();
        f
    }

    fn same_pos(a: &LumenQuadInstance, b: &LumenQuadInstance) -> bool {
        [a.x0, a.y0, a.x1, a.y1, a.ta, a.ba] == [b.x0, b.y0, b.x1, b.y1, b.ta, b.ba]
    }

    #[test]
    fn authoritative_cast_adds_subtle_nonoverlapping_bands_without_touching_state() {
        let pane = [384, 384];
        let c = Camera::fit(64, pane);
        let f = fronts(19, 23, FrontKind::Rain, Direction::East);
        let saved = f.clone();
        let mut q = Vec::new();
        let mut later = Vec::new();
        assert_eq!(append(&f, 64, c, pane, 0.0, &mut q), 5);
        assert_eq!(append(&f, 64, c, pane, 1.0, &mut later), 5);
        assert_eq!(f, saved);
        assert!(q.windows(2).all(|p| p[0].y1 == p[1].y0));
        assert!(q
            .iter()
            .all(|p| p.flags == 0 && p.ta <= 0.24 && p.ba <= 0.24));
        assert!(q
            .iter()
            .zip(later)
            .all(|(a, b)| b.x0 > a.x0 && b.y0 == a.y0));
    }

    #[test]
    fn map_and_viewport_clipping_is_clean_and_output_budget_is_whole() {
        let pane = [512, 256]; // map letterboxes horizontally
        let c = Camera::fit(64, pane);
        let f = fronts(0, 0, FrontKind::Snow, Direction::North);
        let mut q = Vec::new();
        append(&f, 64, c, pane, f32::NAN, &mut q);
        assert!(!q.is_empty() && q.len() <= 5);
        assert!(q
            .iter()
            .all(|p| p.x0 >= 128.0 && p.x1 <= 384.0 && p.y0 >= 0.0 && p.y1 <= 256.0));
        let mut exact = Vec::new();
        append(&f, 64, c, pane, 1.0, &mut exact);
        assert!(q.iter().zip(&exact).all(|(a, b)| same_pos(a, b)));
        // This test reserves budget, not game geometry or memory caches.
        let mut nearly_full = vec![q[0]; MAX_FRAME_QUADS - 4];
        assert_eq!(append(&f, 64, c, pane, 1.0, &mut nearly_full), 0);
        let empty = Skyfronts::new(64).unwrap();
        assert_eq!(append(&empty, 64, c, pane, 1.0, &mut q), 0);
        assert_eq!(
            append(&f, 64, Camera::fit(128, [64, 64]), [64, 64], 1.0, &mut q),
            0
        );
    }
}
