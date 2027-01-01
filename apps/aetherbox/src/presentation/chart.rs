// SPDX-License-Identifier: Apache-2.0
//! The sea chart fills only the non-interactive margin around a finite map.
//! The gold survey ticks meet the actual cell boundary at eighths of a side.
use super::LumenQuadInstance as Quad;
use crate::view::{Camera, MAX_FRAME_QUADS};

const MAX: usize = 68;

pub(super) fn surround(side: u16, camera: Camera, pane: [u16; 2], out: &mut Vec<Quad>) {
    if pane.contains(&0) || side == 0 || out.len() + MAX > MAX_FRAME_QUADS - 2500 {
        return;
    }
    let [width, height] = pane.map(f32::from);
    let [x, y] = camera.origin(pane);
    let edge = camera.pitch() * f32::from(side);
    let (r, b) = (x + edge, y + edge);
    if x <= 0. && y <= 0. && r >= width && b >= height {
        return;
    }
    let mut panel = |[left, top, right, bottom]: [f32; 4],
                     [tr, tg, tb]: [f32; 3],
                     [br, bg, bb]: [f32; 3],
                     alpha: f32| {
        let x0 = left.max(0.);
        let x1 = right.min(width);
        let y0 = top.max(0.);
        let y1 = bottom.min(height);
        if x0 < x1 && y0 < y1 {
            out.push(Quad {
                x0,
                x1,
                y0,
                y1,
                u0: 0.,
                u1: 0.,
                v0: 0.,
                v1: 0.,
                tr,
                tg,
                tb,
                ta: alpha,
                br,
                bg,
                bb,
                ba: alpha,
                flags: 0,
            });
        }
    };
    let dark = [0.025, 0.079, 0.165];
    let blue = [0.042, 0.169, 0.307];
    let aqua = [0.35, 0.81, 0.87];
    let ochre = [0.97, 0.75, 0.43];
    panel([0., 0., width, y], dark, blue, 1.);
    panel([0., b, width, height], blue, dark, 1.);
    panel([0., y, x, b], blue, dark, 1.);
    panel([r, y, width, b], blue, dark, 1.);
    // Graticules stay registered to the board under both pan and zoom.
    let line = (width.min(height) / 800.).clamp(1., 2.);
    for rect in [
        [x, y - line, r, y],
        [x, b, r, b + line],
        [x - line, y, x, b],
        [r, y, r + line, b],
        [x, y - 4. * line, r, y - 3. * line],
        [x, b + 3. * line, r, b + 4. * line],
        [x - 4. * line, y, x - 3. * line, b],
        [r + 3. * line, y, r + 4. * line, b],
    ] {
        panel(rect, aqua, aqua, 0.49);
    }
    for n in 1..8 {
        let step = n as f32 * edge / 8.;
        let u = x + step;
        let v = y + step;
        let len = line * if n % 2 == 0 { 10. } else { 6. };
        for rect in [
            [u, 0., u + line, y],
            [u, b, u + line, height],
            [0., v, x, v + line],
            [r, v, width, v + line],
        ] {
            panel(rect, aqua, aqua, 0.10);
        }
        for rect in [
            [u, y - len, u + line, y],
            [u, b, u + line, b + len],
            [x - len, v, x, v + line],
            [r, v, r + len, v + line],
        ] {
            panel(rect, ochre, ochre, 0.86);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chart_never_masks_a_playable_cell() {
        let side = 64;
        for pane in [[864, 1728], [1728, 864], [1, 1], [360, 443]] {
            for span in [8., 64., 120.] {
                let mut camera = Camera::explore(side, pane);
                camera.focus(side, pane, [31, 31], Some(span));
                let mut quads = Vec::new();
                surround(side, camera, pane, &mut quads);
                assert!(quads.len() <= MAX);
                if span == 64. && pane[0] != pane[1] {
                    assert!(!quads.is_empty())
                }
                let [l, t] = camera.origin(pane);
                let edge = camera.pitch() * f32::from(side);
                for q in quads {
                    assert!(q.x0 >= 0. && q.x1 <= f32::from(pane[0]) && q.x0 < q.x1);
                    assert!(q.y0 >= 0. && q.y1 <= f32::from(pane[1]) && q.y0 < q.y1);
                    assert!(q.x1 <= l || q.x0 >= l + edge || q.y1 <= t || q.y0 >= t + edge);
                }
            }
        }
    }
}
