// SPDX-License-Identifier: Apache-2.0
//! Top-down CPU presentation adapter. The resulting LUMEN packets do not prove a GPU present.
use eidolith::entropy::{EntropyCell, EntropyMaterial};
use eidolith::lumen_aion::{EnvWeights, LumenAionPipeline, LumenQuadInstance, SpriteSubmission};
use eidolith::nexus::DeterministicRng;
use eidolith_prometheus::{chroma::GrayScottField, png::encode_rgba_png};

pub const MAX_FRAME_QUADS: usize = 16_384;
const AXIS_BUDGET: u16 = 120;
// The full-world button fits exactly; pinch can pull back far enough to
// frame the board. The close limit describes geometry, not sprite fidelity.
const OVERVIEW_FIT_RATIO: f32 = 0.54;
const CLOSE_TILE_PIXELS: f32 = 384.0;
const CLOSE_VISIBLE_TILES: f32 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    center: [f32; 2],
    pitch: f32,
    pane: [u16; 2],
    free_edges: bool,
}

impl Camera {
    pub fn fit(side: u16, pane: [u16; 2]) -> Self {
        Self {
            center: [f32::from(side) * 0.5; 2],
            pitch: f32::from(pane[0].min(pane[1]).max(1)) / f32::from(side.max(1)),
            pane,
            free_edges: false,
        }
    }

    /// The interactive map may drift past a coast. An edge tile can reach
    /// the middle of the display, including above an open tool drawer.
    /// Keep fixed-frame previews and their coordinate conventions unchanged.
    pub fn explore(side: u16, pane: [u16; 2]) -> Self {
        Self { free_edges: true, ..Self::fit(side, pane) }
    }

    fn zoom_bounds(self, side: u16, pane: [u16; 2]) -> [f32; 2] {
        let fit = Self::fit(side, pane).pitch;
        let short_axis = f32::from(pane[0].min(pane[1]).max(1));
        if self.free_edges {
            // From a framed island to a single courtyard. Retain the
            // previous pixel ceiling on very small render targets.
            return [fit * 0.36, (short_axis * 0.75).max(CLOSE_TILE_PIXELS).max(fit)];
        }
        let close = CLOSE_TILE_PIXELS.max(short_axis / CLOSE_VISIBLE_TILES).max(fit);
        [fit * OVERVIEW_FIT_RATIO, close]
    }

    /// Keep the world-space view and relative zoom when a fold or rotation
    /// changes the render pane. An overview still frames the whole world.
    pub fn resize(&mut self, side: u16, pane: [u16; 2]) {
        if pane == self.pane || pane.contains(&0) {
            return;
        }
        let ratio = Self::fit(side, pane).pitch / Self::fit(side, self.pane).pitch;
        let [min, max] = self.zoom_bounds(side, pane);
        self.pitch = (self.pitch * ratio).clamp(min, max);
        self.pane = pane;
        self.clamp_center(side, pane);
    }

    fn clamp_center(&mut self, side: u16, pane: [u16; 2]) {
        let edge = f32::from(side);
        for (center, pixels) in self.center.iter_mut().zip(pane) {
            let half = f32::from(pixels) / (2.0 * self.pitch);
            *center = if self.free_edges && side > 0 {
                center.clamp(0.5, edge - 0.5)
            } else if half >= edge * 0.5 {
                edge * 0.5
            } else {
                center.clamp(half, edge - half)
            };
        }
    }

    pub(crate) fn origin(self, pane: [u16; 2]) -> [f32; 2] {
        [
            f32::from(pane[0]) * 0.5 - self.center[0] * self.pitch,
            f32::from(pane[1]) * 0.5 - self.center[1] * self.pitch,
        ]
    }

    pub(crate) fn pitch(self) -> f32 {
        self.pitch
    }

    /// Focus on a tile, framing a neighborhood on first arrival. Tracking
    /// keeps the player's subsequent zoom and respects the same edge clamps.
    pub fn focus(&mut self, side: u16, pane: [u16; 2], tile: [u16; 2], span: Option<f32>) {
        if tile.iter().any(|&n| n >= side) { return; }
        self.resize(side, pane);
        if let Some(tiles) = span.filter(|v| v.is_finite() && *v > 0.) {
            let [min, max] = self.zoom_bounds(side, pane);
            self.pitch = (f32::from(pane[0].min(pane[1])) / tiles).clamp(min, max);
        }
        self.center = tile.map(|n| f32::from(n) + 0.5);
        self.clamp_center(side, pane);
    }

    /// Approach a moving subject in display time. Widen the lens while
    /// crossing the map so a distant jump does not race past at street scale.
    pub fn glide(&mut self, side: u16, pane: [u16; 2], tile: [u16; 2], span: f32, dt: f32) {
        if pane.contains(&0) || tile.iter().any(|&n| n >= side)
            || !span.is_finite() || span <= 0. || !dt.is_finite() || dt <= 0.
        {
            return;
        }
        self.resize(side, pane);
        let goal = tile.map(|n| f32::from(n) + 0.5);
        let distance = (self.center[0] - goal[0]).abs().max((self.center[1] - goal[1]).abs());
        let dt = dt.min(0.25);
        let [min, max] = self.zoom_bounds(side, pane);
        let lens = f32::from(pane[0].min(pane[1])) / span.max((distance * 1.6).min(f32::from(side)));
        let pitch = lens.clamp(min, max);
        let zoom_rate = if pitch < self.pitch { 9.0 } else { 3.0 };
        self.pitch *= ((pitch / self.pitch).ln() * (1.0 - (-zoom_rate * dt).exp())).exp();
        let speed = if distance > span { 1.9 } else { 5.2 };
        let weight = 1.0 - (-speed * dt).exp();
        for (current, target) in self.center.iter_mut().zip(goal) {
            *current += (target - *current) * weight;
        }
        self.clamp_center(side, pane);
    }

    /// Drag the board by a screen-space pixel delta.
    pub fn pan(&mut self, side: u16, pane: [u16; 2], delta: [f32; 2]) {
        if delta.iter().all(|axis| axis.is_finite()) {
            for (center, d) in self.center.iter_mut().zip(delta) {
                *center -= d / self.pitch;
            }
            self.clamp_center(side, pane);
        }
    }

    /// Zoom around the pixel anchor, except where world edges require clamping.
    pub fn zoom_at(&mut self, side: u16, pane: [u16; 2], anchor: [f32; 2], factor: f32) {
        if !factor.is_finite() || factor <= 0.0 || !inside(pane, anchor) {
            return;
        }
        let [min, max] = self.zoom_bounds(side, pane);
        let pitch = (self.pitch * factor).clamp(min, max);
        for ((center, anchor), pixels) in self.center.iter_mut().zip(anchor).zip(pane) {
            let offset = anchor - f32::from(pixels) * 0.5;
            *center += offset / self.pitch - offset / pitch;
        }
        self.pitch = pitch;
        self.clamp_center(side, pane);
    }

    pub fn hit(self, side: u16, pane: [u16; 2], point: [f32; 2]) -> Option<[u16; 2]> {
        if !inside(pane, point) {
            return None;
        }
        let origin = self.origin(pane);
        let x = ((point[0] - origin[0]) / self.pitch).floor();
        let y = ((point[1] - origin[1]) / self.pitch).floor();
        (x >= 0.0 && y >= 0.0 && x < f32::from(side) && y < f32::from(side))
            .then_some([x as u16, y as u16])
    }
}

fn inside(pane: [u16; 2], point: [f32; 2]) -> bool {
    point
        .into_iter()
        .zip(pane)
        .all(|(v, n)| v >= 0.0 && v < f32::from(n))
}

fn surface_color(cell: EntropyCell) -> [f32; 4] {
    let height = (cell.elevation_cm.clamp(-3000, 6000) as f32 / 12_000.0 + 0.86).clamp(0.6, 1.25);
    let blend = |a: [f32; 3], b: [f32; 3], t: f32| {
        std::array::from_fn::<_, 3, _>(|i| a[i] + (b[i] - a[i]) * t)
    };
    let solid = match cell.material {
        EntropyMaterial::Air => [0.14, 0.19, 0.22],
        EntropyMaterial::Soil => blend(
            [0.42, 0.32, 0.18],
            [0.29, 0.52, 0.25],
            f32::from(cell.vegetation_mu.min(500)) / 500.0,
        ),
        EntropyMaterial::Stone => [0.45, 0.49, 0.50],
        EntropyMaterial::Timber => [0.47, 0.31, 0.18],
        EntropyMaterial::Sand => [0.73, 0.60, 0.38],
        EntropyMaterial::Rubble => [0.47, 0.42, 0.36],
        EntropyMaterial::FirebreakStone => [0.64, 0.61, 0.56],
        EntropyMaterial::Bedrock => [0.28, 0.30, 0.34],
    };
    let rgb = if cell.lava_mu > 0 || cell.burning {
        [0.98, 0.28, 0.07]
    } else if cell.ice_mu > 0 {
        blend(
            solid,
            [0.66, 0.87, 0.92],
            (cell.ice_mu.min(80) as f32 + 1.0) / 81.0,
        )
    } else if cell.water_mu > 0 {
        blend(
            [0.20, 0.64, 0.65],
            [0.07, 0.24, 0.46],
            cell.water_mu.min(256) as f32 / 256.0,
        )
    } else {
        let lit = solid.map(|v| (v * height).min(1.0));
        if cell.material.is_flammable() {
            let bloom = f32::from(cell.influence_fields[2].min(750)) / 1000.0;
            let blight = f32::from(cell.influence_fields[3].min(750)) / 1000.0;
            blend(
                blend(lit, [0.46, 0.62, 0.35], bloom),
                [0.38, 0.22, 0.42],
                blight,
            )
        } else {
            lit
        }
    };
    [rgb[0], rgb[1], rgb[2], 1.0]
}

/// Visible world cells are sampled on a coarse regular grid for large overview panes.
/// Sampling is read only; world coordinate hit testing always retains native resolution.
pub fn build_frame(
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    get: impl FnMut(u16, u16) -> Option<EntropyCell>,
) -> Vec<LumenQuadInstance> {
    frame_pipeline(side, camera, pane, None, get)
        .map_or_else(Vec::new, |pipeline| pipeline.last_quads().to_vec())
}

/// A bounded headless map capture. Chroma pigment is art only, not terrain state.
pub fn reference_png(
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    seed: u64,
    get: impl FnMut(u16, u16) -> Option<EntropyCell>,
) -> Option<Vec<u8>> {
    if pane
        .iter()
        .any(|&dimension| dimension == 0 || dimension > 1024)
    {
        return None;
    }
    let mut rng = DeterministicRng::new(seed ^ 0x5049_474d_454e_5401);
    let pigment = GrayScottField::simulate(48, 48, 0.036, 0.062, 220, rng.next_u64());
    let pipeline = frame_pipeline(side, camera, pane, Some(&pigment), get)?;
    Some(encode_rgba_png(
        u32::from(pane[0]),
        u32::from(pane[1]),
        &pipeline.rasterize_reference_rgba(),
    ))
}

fn frame_pipeline(
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    pigment: Option<&GrayScottField>,
    mut get: impl FnMut(u16, u16) -> Option<EntropyCell>,
) -> Option<LumenAionPipeline> {
    if pane.contains(&0) || side == 0 {
        return None;
    }
    let mut pipeline =
        LumenAionPipeline::new(pane[0].into(), pane[1].into(), MAX_FRAME_QUADS, 0, 0);
    pipeline.config.dynamic_lights = false;
    pipeline.config.parallax = false;
    pipeline.config.sprite_batching = false;
    pipeline.config.streamed_textures = false;
    pipeline.config.post_processing = false;
    pipeline.config.layered_fog_weather = false;

    let origin = camera.origin(pane);
    let axis = |i: usize| {
        let size = f32::from(pane[i]);
        let a = (-origin[i] / camera.pitch)
            .floor()
            .clamp(0.0, f32::from(side)) as u16;
        let b = ((size - origin[i]) / camera.pitch)
            .ceil()
            .clamp(0.0, f32::from(side)) as u16;
        (a, b)
    };
    let (left, right) = axis(0);
    let (top, bottom) = axis(1);
    let span = u32::from((right - left).max(bottom - top));
    let stride = ((span + u32::from(AXIS_BUDGET - 1)) / u32::from(AXIS_BUDGET)).max(1) as u16;
    // Anchor LOD blocks to the world, not the camera, to avoid changing their sample
    // point when the visible edge crosses the next tile at the same scale.
    let blocks = |a: u16, b: u16| ((a / stride * stride)..b).step_by(usize::from(stride));
    for y in blocks(top, bottom) {
        for x in blocks(left, right) {
            let center = |p: u16| p.saturating_add(stride / 2).min(side - 1);
            let Some(cell) = get(center(x), center(y)) else {
                continue;
            };
            let x0 = (origin[0] + f32::from(x) * camera.pitch).max(0.0);
            let y0 = (origin[1] + f32::from(y) * camera.pitch).max(0.0);
            let x1 = (origin[0] + f32::from(x.saturating_add(stride).min(side)) * camera.pitch)
                .min(f32::from(pane[0]));
            let y1 = (origin[1] + f32::from(y.saturating_add(stride).min(side)) * camera.pitch)
                .min(f32::from(pane[1]));
            if x1 > x0 && y1 > y0 {
                let mut rgba = surface_color(cell);
                if let Some(pigment) = pigment {
                    let v = pigment
                        .sample_tiled(f32::from(center(x)) / 48.0, f32::from(center(y)) / 48.0);
                    let shade = 0.93 + 0.17 * v.clamp(0.0, 1.0);
                    if cell.lava_mu == 0 && !cell.burning {
                        for c in &mut rgba[..3] {
                            *c = (*c * shade).min(1.0);
                        }
                    }
                }
                pipeline.submit_sprite(SpriteSubmission {
                    tex_id: 0,
                    layer: 0,
                    x: x0,
                    y: y0,
                    w: x1 - x0,
                    h: y1 - y0,
                    rgba,
                    flags: 0,
                });
            }
        }
    }
    pipeline.build_frame_packets(0.0, 0.0, EnvWeights::default(), None, &[], 0.0);
    Some(pipeline)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interactive_camera_centers_corner_tiles_and_drags_from_fit() {
        for side in [64, 128, 256] {
            let pane = [864, 1440];
            let mut camera = Camera::explore(side, pane);
            let middle = [432., 720.];
            assert_eq!(camera.origin(pane), Camera::fit(side, pane).origin(pane));
            let before = camera.origin(pane);
            camera.pan(side, pane, [48., -90.]);
            let after = camera.origin(pane);
            assert!((after[0] - before[0] - 48.).abs() < 0.001);
            assert!((after[1] - before[1] + 90.).abs() < 0.001);
            camera.pan(side, pane, [1e7, -1e7]);
            assert_eq!(camera.hit(side, pane, middle), Some([0, side - 1]));
            assert_eq!(camera.hit(side, pane, [0., 0.]), None);
            camera.focus(side, pane, [side - 1, 0], Some(6.));
            assert_eq!(camera.hit(side, pane, middle), Some([side - 1, 0]));
            let folded = [1650, 1400];
            camera.resize(side, folded);
            assert_eq!(camera.hit(side, folded, [825., 700.]), Some([side - 1, 0]));
        }
    }

    #[test]
    fn interactive_pinch_tracks_a_moving_focus_across_the_zoom_range() {
        for pane in [[864, 1680], [1830, 1380], [1280, 900]] {
            let side = 256;
            let mut cam = Camera::explore(side, pane);
            let start = [321.25, 460.75];
            let end = [434.5, 300.5];
            let project = |camera: Camera, point: [f32; 2]| {
                let [x, y] = camera.origin(pane);
                [(point[0] - x) / camera.pitch(), (point[1] - y) / camera.pitch()]
            };
            let world = project(cam, start);
            cam.zoom_at(side, pane, start, 3.25);
            cam.pan(side, pane, [end[0] - start[0], end[1] - start[1]]);
            let now = project(cam, end);
            for i in 0..2 {
                assert!((world[i] - now[i]).abs() < 0.0001);
            }
            let center = pane.map(|n| f32::from(n) * 0.5);
            cam.zoom_at(side, pane, center, f32::MAX);
            assert_eq!(cam.pitch(), f32::from(pane[0].min(pane[1])) * 0.75);
            cam.zoom_at(side, pane, center, f32::MIN_POSITIVE);
            assert_eq!(cam.pitch(), Camera::fit(side, pane).pitch() * 0.36);
            let before = cam;
            cam.pan(side, pane, [f32::NAN, 3.]);
            cam.zoom_at(side, pane, center, f32::INFINITY);
            assert_eq!(cam, before);
        }
    }

    #[test]
    fn camera_fit_zoom_and_drag_respect_edges() {
        let side = 64;
        let pane = [480, 320];
        let mut cam = Camera::fit(side, pane);
        assert_eq!(cam.hit(side, pane, [79.0, 0.0]), None);
        assert_eq!(cam.hit(side, pane, [80.0, 0.0]), Some([0, 0]));
        assert_eq!(cam.hit(side, pane, [399.0, 319.0]), Some([63, 63]));
        let anchor = [275.0, 125.0];
        let initial = cam.hit(side, pane, anchor);
        cam.zoom_at(side, pane, anchor, 4.0);
        assert_eq!(cam.hit(side, pane, anchor), initial);
        cam.pan(side, pane, [100_000.0; 2]);
        assert_eq!(cam.hit(side, pane, [1.0, 1.0]), Some([0, 0]));
        assert_eq!(cam.hit(side, pane, [f32::NAN, 1.0]), None);
    }

    #[test]
    fn fold_and_phone_can_zoom_three_times_closer_and_back_past_full_world() {
        for pane in [[1976_u16, 1540], [1076, 1640], [320, 440]] {
            let side = 128;
            let center = pane.map(|pixels| f32::from(pixels) / 2.0);
            let mut camera = Camera::fit(side, pane);
            let initial_tile = camera.hit(side, pane, center);
            camera.zoom_at(side, pane, center, 1000.0);
            assert!(camera.pitch() >= 3.0 * 96.0);
            assert!(f32::from(pane[0].min(pane[1])) / camera.pitch() <= CLOSE_VISIBLE_TILES);
            assert_eq!(camera.hit(side, pane, center), initial_tile);
            let anchor = [center[0] + 38.75, center[1] - 65.25];
            let under_fingers = camera.hit(side, pane, anchor);
            camera.zoom_at(side, pane, anchor, 0.8);
            assert_eq!(camera.hit(side, pane, anchor), under_fingers);

            camera.pan(side, pane, [-99999., -99999.]);
            camera.zoom_at(side, pane, anchor, 0.00001);
            assert_eq!(camera.pitch(), Camera::fit(side, pane).pitch() * OVERVIEW_FIT_RATIO);
            let [left, top] = camera.origin(pane);
            let span = f32::from(side) * camera.pitch();
            assert!(left > 0.0 && top > 0.0);
            assert_eq!(camera.hit(side, pane, [left + 0.25, top + 0.25]), Some([0, 0]));
            assert_eq!(
                camera.hit(side, pane, [left + span - 0.25, top + span - 0.25]),
                Some([side - 1, side - 1])
            );
            assert_eq!(camera.hit(side, pane, [left - 0.25, top]), None);
        }
    }

    #[test]
    fn fold_resize_preserves_world_fit_and_interior_focus_without_drift() {
        let side = 128;
        let cover = [1076, 1640];
        let inner = [1976, 1540];
        let mut camera = Camera::fit(side, cover);
        camera.resize(side, inner);
        assert_eq!(camera, Camera::fit(side, inner));

        camera.zoom_at(side, inner, [1010., 652.], 12.);
        let focus = camera.center;
        let original = camera;
        for _ in 0..8 {
            camera.resize(side, cover);
            assert_eq!(camera.center, focus);
            camera.resize(side, inner);
            assert_eq!(camera.center, focus);
        }
        assert!((camera.pitch() - original.pitch()).abs() < 0.001);
        camera.resize(side, [0, 1640]);
        assert_eq!(camera.pane, inner);
    }

    #[test]
    fn packets_are_bounded_clipped_and_distinguish_real_water_depth() {
        let pane = [420, 300];
        let side = 512;
        let cam = Camera::fit(side, pane);
        let quads = build_frame(side, cam, pane, |x, _| {
            Some(EntropyCell {
                water_mu: if x < 256 { 8 } else { 512 },
                ..Default::default()
            })
        });
        assert!(quads.len() < MAX_FRAME_QUADS && quads.len() > 2);
        assert!(quads[1].tg > quads.last().unwrap().tg);
        assert!(quads.iter().all(|q| q.x0 >= 0.0
            && q.y0 >= 0.0
            && q.x1 <= f32::from(pane[0]) + 0.001
            && q.y1 <= f32::from(pane[1]) + 0.001));
        assert!(build_frame(side, cam, [0, 2], |_, _| unreachable!()).is_empty());
    }
}
