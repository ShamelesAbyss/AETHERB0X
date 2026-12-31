// SPDX-License-Identifier: Apache-2.0
//! Top-down CPU presentation adapter. The resulting LUMEN packets do not prove a GPU present.
use eidolith::entropy::{EntropyCell, EntropyMaterial};
use eidolith::lumen_aion::{EnvWeights, LumenAionPipeline, LumenQuadInstance, SpriteSubmission};
use eidolith::nexus::DeterministicRng;
use eidolith_prometheus::{chroma::GrayScottField, png::encode_rgba_png};

pub const MAX_FRAME_QUADS: usize = 16_384;
const AXIS_BUDGET: u16 = 120;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    center: [f32; 2],
    pitch: f32,
}

impl Camera {
    pub fn fit(side: u16, pane: [u16; 2]) -> Self {
        Self {
            center: [f32::from(side) * 0.5; 2],
            pitch: f32::from(pane[0].min(pane[1]).max(1)) / f32::from(side.max(1)),
        }
    }

    fn clamp_center(&mut self, side: u16, pane: [u16; 2]) {
        let edge = f32::from(side);
        for (center, pixels) in self.center.iter_mut().zip(pane) {
            let half = f32::from(pixels) / (2.0 * self.pitch);
            *center = if half >= edge * 0.5 {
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
        let fit = Self::fit(side, pane).pitch;
        let pitch = (self.pitch * factor).clamp(fit, fit.max(96.0));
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
