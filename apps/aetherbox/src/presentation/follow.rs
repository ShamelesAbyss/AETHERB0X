// SPDX-License-Identifier: Apache-2.0
//! A personal enamel pennant, anchored to the followed worker's actual tile.
//! Presentation only. A crowd on one tile must never suggest false precision.
use super::{Camera, LumenQuadInstance, WorldUi};

const INK: [u8; 3] = [11, 26, 40];
const GOLD: [u8; 3] = [255, 218, 143];
// Same order as HearthMark.ENAMEL on the Android family trail.
const GLAZE: [[u8; 3]; 7] = [
    [85, 217, 188],
    [255, 132, 117],
    [250, 182, 70],
    [180, 165, 255],
    [141, 212, 255],
    [255, 171, 198],
    [184, 219, 99],
];

impl WorldUi {
    /// Never cover the tools or truncate other packets to draw a selection.
    pub fn append_follow_mark(
        &self,
        worker: u32,
        tile: [u16; 2],
        camera: Camera,
        pane: [u16; 2],
        cap: usize,
        out: &mut Vec<LumenQuadInstance>,
    ) {
        if self.observing
            || worker == 0
            || pane.contains(&0)
            || out.len().saturating_add(33) > cap.min(crate::view::MAX_FRAME_QUADS)
        {
            return;
        }
        let [ox, oy] = camera.origin(pane);
        let pitch = camera.pitch();
        let cx = ox + (f32::from(tile[0]) + 0.5) * pitch;
        let cy = oy + (f32::from(tile[1]) + 0.5) * pitch;
        let bottom = self.hud.backing_top(pane);
        let right = f32::from(pane[0]);
        if !(0.0..right).contains(&cx) || !(0.0..bottom).contains(&cy) {
            return;
        }
        let u = (f32::from(pane[0].min(pane[1])) / 256.)
            .round()
            .clamp(1., 7.);
        let ink = GLAZE[worker as usize % 7];
        let mut quad = |x: f32, y: f32, w: f32, h: f32, color: [u8; 3]| {
            let (x0, x1) = (x.round().max(0.), (x + w).round().min(right));
            let (y0, y1) = (y.round().max(0.), (y + h).round().min(bottom));
            if x0 >= x1 || y0 >= y1 {
                return;
            }
            let [r, g, b] = color.map(|n| f32::from(n) / 255.);
            out.push(LumenQuadInstance {
                x0,
                y0,
                x1,
                y1,
                u0: 0.,
                v0: 0.,
                u1: 0.,
                v1: 0.,
                tr: r,
                tg: g,
                tb: b,
                ta: 1.,
                br: r,
                bg: g,
                bb: b,
                ba: 1.,
                flags: 0,
            });
        };
        // Bracket the selected tile with open corners, leaving the worker visible.
        let radius = (pitch * 0.48).clamp(5. * u, 28. * u);
        for dx in [-1., 1.] {
            for dy in [-1., 1.] {
                let x = cx + dx * radius;
                let y = cy + dy * radius;
                let left = x - if dx > 0. { 4. * u } else { 0. };
                let top = y - if dy > 0. { 4. * u } else { 0. };
                quad(left - u, y - u, 6. * u, 3. * u, INK);
                quad(x - u, top - u, 3. * u, 6. * u, INK);
                quad(left, y, 4. * u, u, ink);
                quad(x, top, u, 4. * u, ink);
            }
        }
        // A tiny hanging shield repeats the motif in the resident's enamel pin.
        let bob = (self.start.elapsed().as_secs_f32() * 3.).sin().round() * u;
        let tip = cy - radius - 2. * u + bob;
        if tip < 14. * u || cx < 7. * u || cx + 7. * u > right {
            return;
        }
        let mut stamp =
            |x: f32, y: f32, w: f32, h: f32, c| quad(cx + x * u, tip + y * u, w * u, h * u, c);
        stamp(-6., -14., 13., 11., INK);
        stamp(-4., -3., 9., 1., INK);
        stamp(-2., -2., 5., 1., INK);
        stamp(-1., -1., 3., 1., INK);
        stamp(-5., -13., 11., 1., GOLD);
        stamp(-5., -12., 1., 8., ink);
        stamp(5., -12., 1., 8., ink);
        stamp(-3., -4., 7., 1., ink);
        stamp(-1., -3., 3., 1., ink);
        let rows: [&[u8]; 4] = [
            &[1, 3, 5, 3, 1],
            &[0, 4, 2, 4, 0],
            &[1, 1, 7, 1, 1],
            &[1, 2, 4, 2, 1],
        ];
        let motif = (worker / 2 % 4) as usize;
        for (i, &width) in rows[motif].iter().enumerate() {
            let y = i as f32 - 11.;
            match width {
                0 => (),
                2 | 4 => {
                    let d = f32::from(width) / 2.;
                    stamp(-d, y, 1., 1., ink);
                    stamp(d, y, 1., 1., ink);
                }
                _ => stamp(-f32::from(width / 2), y, f32::from(width), 1., ink),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shared_tile_has_distinct_marks_with_firm_bounds_and_hidden_mode() {
        let mut ui = WorldUi::default();
        for pane in [[1080, 2112], [1024, 810], [360, 600]] {
            let mut camera = Camera::fit(64, pane);
            let tile = [25, 25];
            camera.focus(64, pane, tile, Some(8.));
            let render = |ui: &WorldUi, id, budget| {
                let mut packets = Vec::new();
                ui.append_follow_mark(id, tile, camera, pane, budget, &mut packets);
                packets
            };
            let mut colors = Vec::new();
            for id in [22, 18, 6, 14] {
                let p = render(&ui, id, 33);
                assert!((25..=33).contains(&p.len()));
                assert!(p.iter().all(|q| q.flags == 0
                    && q.x0 >= 0.
                    && q.y0 >= 0.
                    && q.x1 <= pane[0] as f32
                    && q.y1 <= ui.hud.backing_top(pane)));
                assert!(!colors.contains(&[p[2].tr, p[2].tg, p[2].tb]));
                colors.push([p[2].tr, p[2].tg, p[2].tb]);
            }
            assert!(render(&ui, 6, 32).is_empty());
            ui.observing = true;
            assert!(render(&ui, 6, 33).is_empty());
            ui.observing = false;
        }
    }
}
