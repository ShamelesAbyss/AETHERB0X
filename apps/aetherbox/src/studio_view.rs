// SPDX-License-Identifier: Apache-2.0
//! Native AETHERB0X texture composition. Art is synthesized by StudioAtlas;
//! draw packets use the stock EIDOLITH u_surveyor_atlas selector (2).
use crate::studio::{StudioAtlas, StudioFrame, INNER};
use crate::view::{build_frame, Camera, MAX_FRAME_QUADS};
use eidolith::entropy::EntropyCell;
use eidolith::lumen_aion::LumenQuadInstance;

pub const STUDIO_TEXTURE_SELECTOR: u32 = 2;
const AXIS_BUDGET: u16 = 120;
const OVERLAY_QUOTA: usize = 512;
const OVERLAY_SCAN: usize = 16_384;
const FLORA_QUOTA: usize = 128;
const MIN_TEXTURE_PITCH: f32 = 3.5;
const MIN_SPRITE_PITCH: f32 = 7.;

/// Art chooser for a live, caller-supplied visible entity or structure.
/// Position is the world-space foot/pivot in tiles, not top-left pixels.
#[derive(Clone, Copy, Debug)]
pub struct StudioOverlay {
    pub frame: StudioFrame,
    pub motion: Option<StudioFrame>,
    pub moving: bool,
    pub phase: u8,
    pub feet: [f32; 2],
    pub size_tiles: f32,
    pub facing_left: bool,
    pub tint: [f32; 4],
    pub stable_id: u64,
}

#[derive(Clone, Copy)]
struct Drawing {
    bounds: [f32; 4],
    uv: [f32; 4],
    color: [f32; 4],
}
impl Drawing {
    /// Clip positions and UVs together. Reversing U correctly reflects a
    /// sprite and a clipped texture remains a crop, never a stretch.
    fn clipped(self, pane: [u16; 2]) -> Option<LumenQuadInstance> {
        let [l, t, r, b] = self.bounds;
        let [ul, vt, ur, vb] = self.uv;
        let x0 = l.max(0.);
        let y0 = t.max(0.);
        let x1 = r.min(f32::from(pane[0]));
        let y1 = b.min(f32::from(pane[1]));
        if x1 <= x0 || y1 <= y0 || !(r > l && b > t) || !self.bounds.into_iter().all(f32::is_finite)
        {
            return None;
        }
        let u = |x: f32| (ul + (ur - ul) * ((x - l) / (r - l))).clamp(0., 1.);
        let v = |y: f32| (vt + (vb - vt) * ((y - t) / (b - t))).clamp(0., 1.);
        let [tr, tg, tb, ta] = self
            .color
            .map(|v| if v.is_finite() { v.clamp(0., 1.) } else { 0. });
        Some(LumenQuadInstance {
            x0,
            y0,
            x1,
            y1,
            u0: u(x0),
            v0: v(y0),
            u1: u(x1),
            v1: v(y1),
            tr,
            tg,
            tb,
            ta,
            br: tr,
            bg: tg,
            bb: tb,
            ba: ta,
            flags: STUDIO_TEXTURE_SELECTOR,
        })
    }
}

fn world_sprite(
    atlas: &StudioAtlas,
    origin: [f32; 2],
    pitch: f32,
    pane: [u16; 2],
    side: u16,
    overlay: StudioOverlay,
) -> Option<(f32, u64, LumenQuadInstance)> {
    if !overlay
        .feet
        .into_iter()
        .all(|v| (0. ..f32::from(side)).contains(&v))
        || !(0.18..=5.).contains(&overlay.size_tiles)
    {
        return None;
    }
    let key = if overlay.moving && overlay.phase % 2 == 1 {
        overlay.motion.unwrap_or(overlay.frame)
    } else {
        overlay.frame
    };
    let mut uv = atlas.uv(key);
    let [mut px, py] = atlas.pivot(key).map(|v| v / INNER as f32);
    if overlay.facing_left {
        uv.swap(0, 2);
        px = 1. - px;
    }
    let [wx, wy] = overlay.feet;
    let sx = origin[0] + wx * pitch;
    let sy = origin[1] + wy * pitch;
    let size = overlay.size_tiles * pitch;
    let (x, y) = (sx - px * size, sy - py * size);
    let q = Drawing {
        bounds: [x, y, x + size, y + size],
        uv,
        color: overlay.tint,
    }
    .clipped(pane)?;
    Some((sy, overlay.stable_id, q))
}

/// Draw solid legacy terrain below the texture LOD or if the studio is absent.
/// At native detail actual cells choose material and measured vegetation; caller
/// overlays get priority over ambient trees. Packet order remains terrain first,
/// then y-sorted sprites. Texture selection is constant whenever possible so it
/// remains one renderer batch with one immutable atlas upload.
pub fn build_studio_frame(
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    studio: Option<&StudioAtlas>,
    mut get: impl FnMut(u16, u16) -> Option<EntropyCell>,
    overlays: impl IntoIterator<Item = StudioOverlay>,
) -> Vec<LumenQuadInstance> {
    let Some(atlas) = studio else {
        return build_frame(side, camera, pane, get);
    };
    let pitch = camera.pitch();
    if pane.contains(&0) || side == 0 || !pitch.is_finite() || pitch <= 0. {
        return Vec::new();
    }
    if pitch < MIN_TEXTURE_PITCH {
        return build_frame(side, camera, pane, get);
    }
    let origin = camera.origin(pane);
    let axis = |i: usize| {
        let size = f32::from(pane[i]);
        let s = f32::from(side);
        let a = (-origin[i] / pitch).floor().clamp(0., s) as u16;
        let b = ((size - origin[i]) / pitch).ceil().clamp(0., s) as u16;
        (a, b)
    };
    let (left, right) = axis(0);
    let (top, bottom) = axis(1);
    let span = (right - left).max(bottom - top);
    let stride = (u32::from(span) + u32::from(AXIS_BUDGET - 1)) / u32::from(AXIS_BUDGET);
    let stride = (stride as u16).max(1);
    let aligned = |a, b| ((a / stride * stride)..b).step_by(stride.into());
    let mut ground = Vec::new();
    let mut flora = Vec::new();
    for y in aligned(top, bottom) {
        for x in aligned(left, right) {
            let center = |n: u16| n.saturating_add(stride / 2).min(side - 1);
            let Some(c) = get(center(x), center(y)) else {
                continue;
            };
            let bounds = [
                origin[0] + f32::from(x) * pitch,
                origin[1] + f32::from(y) * pitch,
                origin[0] + f32::from(x.saturating_add(stride).min(side)) * pitch,
                origin[1] + f32::from(y.saturating_add(stride).min(side)) * pitch,
            ];
            let key = StudioFrame::terrain(&c);
            // Low-contrast elevation seasoning complements rather than replaces
            // real material textures. Active fire brightens only a burning dry cell.
            let shade = (0.83 + c.elevation_cm.clamp(-256, 512) as f32 / 3200.).clamp(0.69, 1.);
            let color = if c.burning && c.water_mu == 0 && c.lava_mu == 0 {
                [1., 0.73, 0.55, 1.]
            } else {
                [shade, shade, shade, 1.]
            };
            if let Some(q) = (Drawing {
                bounds,
                uv: atlas.uv(key),
                color,
            })
            .clipped(pane)
            {
                ground.push(q);
                if ground.len() == MAX_FRAME_QUADS - OVERLAY_QUOTA {
                    return ground;
                }
            }
            if pitch >= MIN_SPRITE_PITCH
                && stride == 1
                && flora.len() < FLORA_QUOTA
                && key == StudioFrame::Woodland
                && c.vegetation_mu >= 440
                && !c.burning
            {
                let h = (u32::from(x).wrapping_mul(0x9e37_79b1)
                    ^ u32::from(y).wrapping_mul(0x85eb_ca77))
                .wrapping_mul(0xc2b2_ae35);
                if (h >> 15) % 9 == 0 {
                    let tree = if c.temp_d10 < 35 {
                        StudioFrame::Spire
                    } else if c.soil_moisture_mu > 520 {
                        StudioFrame::Willow
                    } else {
                        StudioFrame::Oak
                    };
                    let o = StudioOverlay {
                        frame: tree,
                        motion: None,
                        moving: false,
                        phase: 0,
                        feet: [f32::from(x) + 0.5, f32::from(y) + 0.72],
                        size_tiles: 1.32,
                        facing_left: h & 1 == 1,
                        tint: [shade, shade, shade, 1.],
                        stable_id: (1u64 << 63) | (u64::from(y) << 16) | u64::from(x),
                    };
                    if let Some(q) = world_sprite(atlas, origin, pitch, pane, side, o) {
                        flora.push(q);
                    }
                }
            }
        }
    }
    if pitch < MIN_SPRITE_PITCH {
        return ground;
    }
    let mut sprites = Vec::new();
    for o in overlays.into_iter().take(OVERLAY_SCAN) {
        if let Some(q) = world_sprite(atlas, origin, pitch, pane, side, o) {
            sprites.push(q);
        }
        if sprites.len() == OVERLAY_QUOTA {
            break;
        }
    }
    let left = OVERLAY_QUOTA - sprites.len();
    sprites.extend(flora.into_iter().take(left));
    sprites.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    ground.extend(sprites.into_iter().map(|(_, _, q)| q));
    ground
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_clip_preserves_texel_position_and_reversed_u() {
        let a = Drawing {
            bounds: [-8., -4., 8., 12.],
            uv: [0.4, 0.25, 0.2, 0.5],
            color: [1.; 4],
        }
        .clipped([64, 64])
        .unwrap();
        assert_eq!((a.x0, a.y0, a.x1, a.y1), (0., 0., 8., 12.));
        assert!((a.u0 - 0.3).abs() < 1e-6);
        assert!((a.v0 - 0.3125).abs() < 1e-6);
        assert_eq!((a.u1, a.v1, a.flags), (0.2, 0.5, STUDIO_TEXTURE_SELECTOR));
    }

    #[test]
    fn atlas_terrain_and_supplied_walk_frame_keep_registered_pivots() {
        let atlas = StudioAtlas::bake(52).unwrap();
        let camera = Camera::fit(4, [80, 80]);
        let o = StudioOverlay {
            frame: StudioFrame::Grazer,
            motion: Some(StudioFrame::GrazerWalk),
            moving: true,
            phase: 1,
            feet: [1.5, 1.75],
            size_tiles: 1.4,
            facing_left: true,
            tint: [1.; 4],
            stable_id: 7,
        };
        let f = build_studio_frame(
            4,
            camera,
            [80, 80],
            Some(&atlas),
            |_, _| Some(EntropyCell::default()),
            [o],
        );
        assert_eq!(f.len(), 17);
        let m = atlas.uv(StudioFrame::Meadow);
        assert_eq!([f[0].x0, f[0].y0, f[0].x1, f[0].y1], [0., 0., 20., 20.]);
        assert_eq!([f[0].u0, f[0].v0, f[0].u1, f[0].v1], m);
        let u = atlas.uv(StudioFrame::GrazerWalk);
        let actor = f[16];
        assert_eq!(
            [actor.u0, actor.v0, actor.u1, actor.v1],
            [u[2], u[1], u[0], u[3]]
        );
        let peg = atlas.pivot(StudioFrame::GrazerWalk)[1] / INNER as f32;
        assert!((actor.y0 + peg * (actor.y1 - actor.y0) - 35.).abs() < 1e-5);
        let plain = build_studio_frame(
            4,
            camera,
            [8, 8],
            None,
            |_, _| Some(EntropyCell::default()),
            [o],
        );
        assert!(!plain.is_empty());
        assert!(plain.iter().all(|q| q.flags == 0));
    }
}
