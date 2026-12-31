// SPDX-License-Identifier: Apache-2.0
//! Small procedural vortex for live game fronts. Solid LUMEN quads only;
//! the visual overhang does not define the underlying simulated footprint.
use crate::view::{Camera, MAX_FRAME_QUADS};
use eidolith::lumen_aion::LumenQuadInstance;

pub const MAX_QUADS: usize = 18;
const MIN_PITCH: f32 = 3.0;

#[derive(Clone, Copy, Debug)]
pub struct Funnel {
    pub center: (u16, u16),
    pub radius: u8,
    pub clockwise: bool,
    pub tick: u64,
    pub progress: f32,
}

#[derive(Clone, Copy)]
struct Pigment([f32; 4], [f32; 4]);

impl Pigment {
    fn clipped(self, at: f32) -> [f32; 4] {
        std::array::from_fn(|i| self.0[i] + (self.1[i] - self.0[i]) * at)
    }
}

fn layer(bounds: [f32; 4], pigment: Pigment, pane: [u16; 2]) -> Option<LumenQuadInstance> {
    let [l, t, r, b] = bounds;
    let x0 = l.max(0.0);
    let x1 = r.min(f32::from(pane[0]));
    let y0 = t.max(0.0);
    let y1 = b.min(f32::from(pane[1]));
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let [tr, tg, tb, ta] = pigment.clipped((y0 - t) / (b - t));
    let [br, bg, bb, ba] = pigment.clipped((y1 - t) / (b - t));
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

fn paint(
    front: Funnel,
    anchor: [f32; 2],
    pitch: f32,
    pane: [u16; 2],
) -> [Option<LumenQuadInstance>; MAX_QUADS] {
    let mut result = [None; MAX_QUADS];
    let progress = if front.progress.is_finite() {
        front.progress.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let turn = (front.tick % 12) as f32 + progress;
    let sign = if front.clockwise { 1.0 } else { -1.0 };
    let phase = turn * sign * std::f32::consts::TAU / 12.0;
    let r = f32::from(front.radius.min(8));
    let height = (pitch * (1.65 + 0.34 * r)).clamp(11.0, 137.0);
    let width = (pitch * (0.42 + 0.23 * r)).clamp(4.0, 60.0);
    let [cx, floor] = anchor;
    let box_band = |x: f32, y: f32, rx: f32, ry: f32| [x - rx, y - ry, x + rx, y + ry];
    // Grounded ochre skirts separated from the airborne grey-violet funnel.
    // Soft starting alpha averts a heavy rectangular ground stroke.
    result[0] = layer(
        box_band(cx, floor + 0.025 * height, 0.64 * width, 0.042 * height),
        Pigment([0.18, 0.16, 0.17, 0.05], [0.26, 0.20, 0.16, 0.36]),
        pane,
    );
    result[1] = layer(
        box_band(
            cx - 0.05 * width,
            floor - 0.025 * height,
            0.38 * width,
            0.043 * height,
        ),
        Pigment([0.49, 0.38, 0.29, 0.06], [0.37, 0.26, 0.20, 0.45]),
        pane,
    );
    // Adjoining asymmetric bands form a curved taper. The shoulders are
    // slate, with a cloudy pale rim; lower rows pick up copper-grey dust.
    const SILHOUETTE: [f32; 7] = [0.82, 1.00, 0.83, 0.68, 0.49, 0.31, 0.18];
    const OPACITY: [f32; 8] = [0.09, 0.56, 0.72, 0.81, 0.87, 0.90, 0.83, 0.48];
    const HUES: [[f32; 3]; 8] = [
        [0.49, 0.51, 0.62],
        [0.36, 0.394, 0.50],
        [0.30, 0.335, 0.433],
        [0.263, 0.291, 0.389],
        [0.220, 0.244, 0.328],
        [0.22, 0.221, 0.274],
        [0.299, 0.265, 0.245],
        [0.37, 0.30, 0.25],
    ];
    for row in 0..7 {
        let h = row as f32 / 7.0;
        let top = floor - height + height * h;
        let bottom = floor - height + height * (row + 1) as f32 / 7.0;
        let t = (1.0 - h) * (1.0 - h);
        let wander = (phase + row as f32 * 0.81).sin();
        let center = cx + width * t * (0.17 * sign + 0.19 * wander);
        let half = width * SILHOUETTE[row];
        let color = |k: usize| [HUES[k][0], HUES[k][1], HUES[k][2], OPACITY[k]];
        result[2 + row] = layer(
            [center - half, top, center + half, bottom],
            Pigment(color(row), color(row + 1)),
            pane,
        );
        // Rotating light visible only on the front arc, contracting around
        // the core. Adjacent lines do not span the footprint or create paths.
        let arc = (phase + row as f32 * 1.05).sin();
        let toward = (phase + row as f32 * 1.05).cos() * 0.5 + 0.5;
        let width_lit = half * (0.21 + 0.44 * toward);
        let offset = (half - width_lit) * arc * 0.90;
        let light = (0.14 + 0.32 * toward) * (1.0 - 0.30 * h);
        result[9 + row] = layer(
            [
                center + offset - width_lit,
                top + (bottom - top) * 0.26,
                center + offset + width_lit,
                top + (bottom - top) * 0.76,
            ],
            Pigment([0.73, 0.76, 0.83, 0.06], [0.55, 0.62, 0.72, light]),
            pane,
        );
    }
    // Two low drifting dust curls add a broad foot without sparks or glitter.
    for i in 0..2 {
        let p = phase + i as f32 * std::f32::consts::PI;
        let reach = p.sin() * width * 0.44;
        let alpha = 0.16 + 0.18 * (p.cos() * 0.5 + 0.5);
        result[16 + i] = layer(
            box_band(
                cx + reach,
                floor - 0.071 * height,
                0.20 * width,
                0.023 * height,
            ),
            Pigment([0.55, 0.44, 0.33, 0.04], [0.52, 0.41, 0.33, alpha]),
            pane,
        );
    }
    result
}

/// Render retained live front only. Fit can hide the effect but never edits it.
/// A near-full native packet refuses a partial funnel.
pub fn append(
    front: Funnel,
    camera: Camera,
    pane: [u16; 2],
    out: &mut Vec<LumenQuadInstance>,
) -> usize {
    let pitch = camera.pitch();
    if front.radius == 0 || pitch < MIN_PITCH || pane.contains(&0) {
        return 0;
    }
    let origin = camera.origin(pane);
    let anchor = [
        origin[0] + (f32::from(front.center.0) + 0.5) * pitch,
        origin[1] + (f32::from(front.center.1) + 0.74) * pitch,
    ];
    let pieces = paint(front, anchor, pitch, pane);
    let accepted = pieces.iter().flatten().count();
    if accepted > MAX_FRAME_QUADS.saturating_sub(out.len()) {
        return 0;
    }
    out.extend(pieces.into_iter().flatten());
    accepted
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Funnel {
        Funnel {
            center: (15, 15),
            radius: 4,
            clockwise: true,
            tick: 4,
            progress: 0.5,
        }
    }

    #[test]
    fn native_shape_has_wide_crown_narrow_foot_and_directional_rolling_light() {
        let pane = [512, 512];
        let camera = Camera::fit(32, pane);
        let front = fixture();
        let mut a = Vec::new();
        assert_eq!(append(front, camera, pane, &mut a), MAX_QUADS);
        assert!(a[3].x1 - a[3].x0 > (a[8].x1 - a[8].x0) * 4.0);
        assert!(a
            .iter()
            .all(|q| q.flags == 0 && q.ta.is_finite() && q.ba <= 1.0));
        let mut b = Vec::new();
        append(
            Funnel {
                clockwise: false,
                ..front
            },
            camera,
            pane,
            &mut b,
        );
        assert_eq!(&a[..2], &b[..2]);
        assert_ne!(&a[9..16], &b[9..16]);
        let mut c = Vec::new();
        append(
            Funnel {
                tick: front.tick + 12,
                ..front
            },
            camera,
            pane,
            &mut c,
        );
        assert_eq!(a, c);
    }

    #[test]
    fn viewport_edges_are_clipped_and_budget_or_disabled_does_not_leave_remnants() {
        let pane = [384, 320];
        let camera = Camera::fit(16, pane);
        let f = Funnel {
            center: (0, 0),
            progress: f32::NAN,
            ..fixture()
        };
        let mut clipped = Vec::new();
        let n = append(f, camera, pane, &mut clipped);
        assert!((1..MAX_QUADS).contains(&n));
        assert!(clipped
            .iter()
            .all(|q| q.x0 >= 0.0 && q.y0 >= 0.0 && q.x1 <= 384.0 && q.y1 <= 320.0));
        let mut nearly_full = vec![clipped[0]; MAX_FRAME_QUADS - 1];
        assert_eq!(append(f, camera, pane, &mut nearly_full), 0);
        assert_eq!(
            append(Funnel { radius: 0, ..f }, camera, pane, &mut clipped),
            0
        );
        assert_eq!(
            append(f, Camera::fit(128, [128, 128]), [128, 128], &mut clipped),
            0
        );
    }
}
