// SPDX-License-Identifier: Apache-2.0
//! Native AETHERB0X texture composition. Art is synthesized by StudioAtlas;
//! draw packets use the stock EIDOLITH u_surveyor_atlas selector (2).
use crate::studio::{StudioAtlas, StudioFrame, INNER};
use crate::view::{build_frame, Camera, MAX_FRAME_QUADS};
use eidolith::entropy::EntropyCell;
use eidolith::lumen_aion::LumenQuadInstance;

mod ocean;
pub(crate) mod verge;
use crate::presentation::{architecture, battle, countryside, figures};
pub(crate) use ocean::Tide;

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
pub(crate) struct Drawing {
    pub bounds: [f32; 4],
    pub uv: [f32; 4],
    pub color: [f32; 4],
}
impl Drawing {
    /// Clip positions and UVs together. Reversing U correctly reflects a
    /// sprite and a clipped texture remains a crop, never a stretch.
    pub(crate) fn clipped(self, pane: [u16; 2]) -> Option<LumenQuadInstance> {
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
    // A single-card consumer gets the portrait. WorldUi composes the whole rig.
    if matches!(key, StudioFrame::Cindercoil | StudioFrame::Flintskitter) {
        let height = if key == StudioFrame::Cindercoil { 18. } else { 16. };
        uv[2] = uv[0] + (uv[2] - uv[0]) * (18. / 32.);
        uv[3] = uv[1] + (uv[3] - uv[1]) * (height / 32.);
    }
    // The first eight columns of a resident frame contain separate garments.
    let resident = figures::body(key);
    if resident {
        uv[0] += 0.25 * (uv[2] - uv[0]);
    }
    // The upper part of the marked-out lot stores the three workshop annexes.
    let start = if key == StudioFrame::StonePad { 14. / 32. } else { 0. };
    uv[1] += start * (uv[3] - uv[1]);
    let [mut px, py] = atlas.pivot(key).map(|v| v / INNER as f32);
    if overlay.facing_left {
        uv.swap(0, 2);
        px = 1. - px;
    }
    let [wx, wy] = overlay.feet;
    let sx = origin[0] + wx * pitch;
    let sy = origin[1] + wy * pitch;
    let size = overlay.size_tiles * pitch;
    let width = if resident { size * 0.75 } else { size };
    let (x, y) = (sx - px * width, sy - py * size);
    let q = Drawing {
        bounds: [x, y + start * size, x + width, y + size],
        uv,
        color: overlay.tint,
    }
    .clipped(pane)?;
    Some((sy, overlay.stable_id, q))
}

// Read each world-aligned LOD sample once. Two guard rows let neighboring
// corner colors use the same terrain derivatives just outside the viewport.
struct TerrainGrid {
    first: [u16; 2],
    width: usize,
    height: usize,
    stride: u16,
    cells: Vec<Option<EntropyCell>>,
}
impl TerrainGrid {
    fn new(
        side: u16,
        stride: u16,
        span: [u16; 4],
        get: &mut impl FnMut(u16, u16) -> Option<EntropyCell>,
    ) -> Self {
        let [l, t, r, b] = span;
        let first = [
            (l / stride).saturating_sub(2),
            (t / stride).saturating_sub(2),
        ];
        let div =
            |v: u16| usize::from(v).saturating_add(usize::from(stride) - 1) / usize::from(stride);
        let end = [(div(r) + 2).min(div(side)), (div(b) + 2).min(div(side))];
        let width = end[0].saturating_sub(first[0] as usize);
        let height = end[1].saturating_sub(first[1] as usize);
        let mut cells = Vec::with_capacity(width * height);
        let center = |i: usize| {
            (i * usize::from(stride) + usize::from(stride) / 2).min(usize::from(side) - 1) as u16
        };
        for y in first[1] as usize..end[1] {
            for x in first[0] as usize..end[0] {
                cells.push(get(center(x), center(y)));
            }
        }
        Self {
            first,
            width,
            height,
            stride,
            cells,
        }
    }
    fn get(&self, x: u16, y: u16) -> Option<EntropyCell> {
        let x = (x / self.stride).checked_sub(self.first[0])? as usize;
        let y = (y / self.stride).checked_sub(self.first[1])? as usize;
        if x >= self.width || y >= self.height {
            return None;
        }
        self.cells[y * self.width + x]
    }
    fn at(&self, x: u16, y: u16, dx: i32, dy: i32) -> Option<(u16, u16, EntropyCell)> {
        let s = i32::from(self.stride);
        let xx = u16::try_from(i32::from(x) + dx * s).ok()?;
        let yy = u16::try_from(i32::from(y) + dy * s).ok()?;
        Some((xx, yy, self.get(xx, yy)?))
    }
}

fn dry(c: EntropyCell) -> bool {
    c.water_mu == 0 && c.lava_mu == 0 && c.ice_mu == 0 && !c.burning
}

// A high ridge can be glaciated on one side and bare on the other. Calculate
// its normals across both materials, with open water excluded. Keep tall
// spires above the ordinary terrain's 500 cm shading clamp.
fn alpine_light(g: &TerrainGrid, x: u16, y: u16, c: EntropyCell) -> [f32; 4] {
    let here = c.elevation_cm.min(1400) as f32;
    let height = |dx, dy| {
        g.at(x, y, dx, dy)
            .filter(|&(_, _, p)| p.water_mu == 0 && p.lava_mu == 0)
            .map_or(here, |(_, _, p)| p.elevation_cm.clamp(-500, 1400) as f32)
    };
    let (w, e, n, s) = (height(-1, 0), height(1, 0), height(0, -1), height(0, 1));
    let east = (e - w) + (height(2, 0) - height(-2, 0)) * 0.35;
    let south = (s - n) + (height(0, 2) - height(0, -2)) * 0.35;
    let slope = (east * 0.9 + south * 0.68) / f32::from(g.stride);
    let ridge = (here - (w + e + n + s) * 0.25).clamp(-90., 90.) / 90.;
    let light = (0.56 + 0.47 * slope / (65. + slope.abs()) + 0.23 * ridge).clamp(0., 1.);
    // Slate shadows under cool skylight, cream highlights on the sunward face.
    [0.36 + 0.64 * light, 0.48 + 0.51 * light, 0.69 + 0.26 * light, 1.]
}

fn art_shade(g: &TerrainGrid, x: u16, y: u16, c: EntropyCell) -> [f32; 4] {
    if c.lava_mu > 0 {
        return [1., 0.92, 0.84, 1.];
    }
    if c.burning && c.water_mu == 0 {
        return [1., 0.73, 0.55, 1.];
    }
    if c.elevation_cm >= 160 && c.water_mu == 0
        && (c.ice_mu != 0 || c.material.is_foundation() || c.temp_d10 < -15)
    {
        return alpine_light(g, x, y, c);
    }
    if c.ice_mu > 0 {
        return [0.83, 0.92, 0.98, 1.];
    }
    if c.water_mu > 0 {
        return ocean::water_light(c);
    }
    let here = c.elevation_cm.clamp(-500, 500) as f32;
    let h = |dx, dy| {
        g.at(x, y, dx, dy)
            .filter(|&(_, _, q)| dry(q))
            .map_or(here, |(_, _, q)| q.elevation_cm.clamp(-500, 500) as f32)
    };
    // Both common derivatives and a wide sample capture real long ridges.
    // World edges or mixed media substitute the current surface rather than
    // synthesizing a drop/embankment at the viewport or shoreline.
    let span = f32::from(g.stride);
    let (w, e, n, s) = (h(-1, 0), h(1, 0), h(0, -1), h(0, 1));
    let slope = (0.72 * (e - w) + 0.89 * (s - n)) / (2. * span);
    let broad = (0.58 * (h(2, 0) - h(-2, 0)) + 0.74 * (h(0, 2) - h(0, -2))) / (4. * span);
    let grade = (slope * 0.035 + broad * 0.020).clamp(-0.27, 0.21);
    let cavity = (((w + e + n + s) * 0.25 - here) / span * 0.036).clamp(0., 0.10);
    let altitude = (here * 0.00031).clamp(-0.04, 0.09);
    let moisture = (f32::from(c.soil_moisture_mu.min(850)) / 850.).clamp(0., 1.);
    let q = (0.87 + grade + altitude - cavity).clamp(0.58, 1.0);
    // A warmer fringe in sun-baked meadows; cool skylight on shaded slopes.
    let grass = if c.vegetation_mu > 0 && c.vegetation_mu <= 450 {
        (1.0 - f32::from(c.vegetation_mu) / 450.0) * 0.32
    } else {
        0.
    };
    [
        (q * (1.0 - 0.18 * moisture + grass)).min(1.),
        q * (0.93 + 0.07 * moisture - 0.4 * grass),
        (q * (0.84 + 0.16 * moisture - grass) + 0.32 * (1.0 - q)).min(1.),
        1.,
    ]
}

fn terrain_uv(atlas: &StudioAtlas, key: StudioFrame, x: u16, y: u16) -> [f32; 4] {
    let mut uv = atlas.uv(key);
    if matches!(
        key,
        StudioFrame::Sand
            | StudioFrame::Meadow
            | StudioFrame::Woodland
            | StudioFrame::Stone
            | StudioFrame::Snow
            | StudioFrame::Ash
    ) {
        // Flips stay inside the existing content rect and its guarded edge.
        // No rotation/atlas traversal is available in stock EIDOLITH packets.
        let h = (u32::from(x).wrapping_mul(0x9e37_79b1) ^ u32::from(y).wrapping_mul(0x85eb_ca77))
            .wrapping_mul(0xc2b2_ae35);
        if h >> 16 & 1 != 0 {
            uv.swap(0, 2);
        }
        if h >> 22 & 1 != 0 {
            uv.swap(1, 3);
        }
    }
    uv
}

fn terrain_gradient(
    g: &TerrainGrid,
    x: u16,
    y: u16,
    c: EntropyCell,
    color: [f32; 4],
    dy: i32,
) -> [f32; 4] {
    let Some((nx, ny, neighbor)) = g.at(x, y, 0, dy) else {
        return color;
    };
    if dry(c) != dry(neighbor)
        || c.lava_mu > 0
        || neighbor.lava_mu > 0
        || c.burning
        || neighbor.burning
        || (c.ice_mu > 0) != (neighbor.ice_mu > 0)
    {
        return color;
    }
    let other = art_shade(g, nx, ny, neighbor);
    std::array::from_fn(|i| (color[i] + other[i]) * 0.5)
}

// Only an exposed settled deposit next to actual shallow water paints a
// silt lip; suspended sediment and general-purpose terrain tint are inert.
const MAX_SILT_QUADS: usize = 64;
const SILT_MIN_PITCH: f32 = 12.0;

fn silt_bank(
    grid: &TerrainGrid,
    tile: [u16; 2],
    c: EntropyCell,
    bounds: [f32; 4],
    pane: [u16; 2],
    out: &mut Vec<LumenQuadInstance>,
) {
    use eidolith::entropy::EntropyMaterial::{Sand, Soil};
    let [x, y] = tile;
    if out.len() >= MAX_SILT_QUADS
        || grid.stride != 1
        || c.deposited_sediment_mu == 0
        || c.water_mu != 0
        || !matches!(c.material, Soil | Sand)
        || c.burning
        || c.is_pillar
        || c.ice_mu != 0
        || c.lava_mu != 0
    {
        return;
    }
    // Select one physical edge, favoring the closest live shallow surface
    // in elevation; the array order breaks ties independently of camera pan.
    let Some(face) = [(0, -1), (-1, 0), (1, 0), (0, 1)]
        .into_iter()
        .enumerate()
        .filter_map(|(i, (dx, dy))| {
            let (_, _, n) = grid.at(x, y, dx, dy)?;
            let rise = i64::from(c.elevation_cm) - i64::from(n.elevation_cm);
            ((0..=32).contains(&rise)
                && (1..=300).contains(&n.water_mu)
                && !n.burning
                && !n.is_pillar
                && n.ice_mu == 0
                && n.lava_mu == 0)
                .then_some((rise, i))
        })
        .min()
        .map(|(_, face)| face)
    else {
        return;
    };
    let [px, py, ex, ey] = bounds;
    let mass = c.deposited_sediment_mu.min(96) as f32 / 96.0;
    let width = 0.065 + mass * 0.14;
    let alpha = 0.23 + mass * 0.28;
    let [r, g, b] = if c.material == Sand {
        [0.54, 0.38, 0.23]
    } else {
        [0.58, 0.42, 0.27]
    };
    let chip = if (x ^ y) & 1 == 0 {
        [0.24, 0.70]
    } else {
        [0.35, 0.78]
    };
    for (l, h, from, to, opacity) in [
        (0.11, 0.89, 0.02, width, alpha),
        (chip[0], chip[1], width * 0.78, width + 0.06, alpha * 0.51),
    ] {
        if out.len() >= MAX_SILT_QUADS {
            break;
        }
        let [u0, v0, u1, v1] = match face {
            0 => [l, from, h, to],
            1 => [from, l, to, h],
            2 => [1. - to, l, 1. - from, h],
            _ => [l, 1. - to, h, 1. - from],
        };
        if let Some(mut q) = (Drawing {
            bounds: [
                px + (ex - px) * u0,
                py + (ey - py) * v0,
                px + (ex - px) * u1,
                py + (ey - py) * v1,
            ],
            uv: [0., 0., 1., 1.],
            color: [r, g, b, opacity],
        })
        .clipped(pane)
        {
            q.flags = 0;
            out.push(q);
        }
    }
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
    get: impl FnMut(u16, u16) -> Option<EntropyCell>,
    overlays: impl IntoIterator<Item = StudioOverlay>,
) -> Vec<LumenQuadInstance> {
    build_studio_frame_with_relief(
        side,
        camera,
        pane,
        studio,
        GroundDetail {
            streets: None,
            garden: None,
            tide: None,
            relief: true,
            paths: None,
            bridges: &[],
        },
        get,
        overlays,
    )
}

pub(crate) struct GroundDetail<'a> {
    pub streets: Option<&'a crate::presentation::settlement::Streets>,
    pub garden: Option<crate::presentation::bloom::Garden<'a>>,
    pub tide: Option<Tide>,
    pub relief: bool,
    pub paths: Option<&'a crate::road_traffic::RoadTraffic>,
    pub bridges: &'a [crate::footbridge_art::BridgeVisual],
}

pub(crate) fn build_studio_frame_with_relief(
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    studio: Option<&StudioAtlas>,
    detail: GroundDetail<'_>,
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
    let frontier = detail.streets.is_some();
    if !frontier && pitch < MIN_TEXTURE_PITCH {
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
    // Reserve space for roads, crops, dense settlements and the Android HUD.
    let axis_budget = if frontier { 92 } else { AXIS_BUDGET };
    let stride = (u32::from(span) + u32::from(axis_budget - 1)) / u32::from(axis_budget);
    let stride = (stride as u16).max(1);
    let aligned = |a, b| ((a / stride * stride)..b).step_by(stride.into());
    let grid = TerrainGrid::new(side, stride, [left, top, right, bottom], &mut get);
    let mut wash = (frontier && detail.relief && stride == 1 && pitch >= 18.)
        .then(|| verge::Wash::new(right - left));
    let mut ground = Vec::new();
    let mut flora = Vec::new();
    let mut crowns = Vec::new();
    let mut landmarks = countryside::Landmarks::default();
    let mut silt = Vec::new();
    let mut marine = Vec::new();
    let mut banks = ocean::Shoreline::default();
    let mut glints = Vec::new();
    let mut currents = Vec::new();
    // Sample across the entire visible forest instead of spending all of
    // the foliage budget along the north edge on large or lush worlds.
    let wooded = |c: &EntropyCell| c.vegetation_mu >= 440 && !c.burning
        && StudioFrame::terrain(c) == StudioFrame::Woodland;
    let flora_limit = if frontier { countryside::Landmarks::LIMIT } else { FLORA_QUOTA };
    // At atlas scale keep woods and ridges legible on the same decimated
    // grid as the land. A coarse stamp still requires a real source cell.
    let landmark_pitch = (pitch * f32::from(stride)).min(7.).max(pitch);
    let tree_odds = if (pitch >= MIN_SPRITE_PITCH && stride == 1) || frontier && landmark_pitch >= 4.5 {
        let count = grid.cells.iter().flatten().filter(|c| wooded(c)).count();
        let chance = if frontier { 45_000 } else if pitch >= 24.0 { 31_000 } else { 19_000 };
        ((flora_limit * 7 / 8) * 65536 / count.max(1)).min(chance)
    } else {
        0
    };
    for y in aligned(top, bottom) {
        for x in aligned(left, right) {
            let Some(c) = grid.get(x, y) else {
                continue;
            };
            let bounds = [
                origin[0] + f32::from(x) * pitch,
                origin[1] + f32::from(y) * pitch,
                origin[0] + f32::from(x.saturating_add(stride).min(side)) * pitch,
                origin[1] + f32::from(y.saturating_add(stride).min(side)) * pitch,
            ];
            if detail.relief && pitch >= SILT_MIN_PITCH {
                silt_bank(&grid, [x, y], c, bounds, pane, &mut silt);
            }
            // A shallow film is traversable at up to 32 units. Show the wet
            // substrate through the film without changing the simulated cell.
            let wet = frontier && countryside::wet_ground(&c);
            let sample = if wet { EntropyCell { water_mu: 0, ..c } } else { c };
            let key = StudioFrame::terrain(&sample);
            let color = art_shade(&grid, x, y, sample);
            let mut top_color = terrain_gradient(&grid, x, y, sample, color, -1);
            let mut bottom_color = terrain_gradient(&grid, x, y, sample, color, 1);
            let mut uv = terrain_uv(atlas, key, x, y);
            if frontier {
                countryside::light([x,y], stride, key, wet, &mut top_color, &mut bottom_color);
            }
            if let Some(tide) = detail.tide {
                if matches!(key, StudioFrame::DeepWater | StudioFrame::Shallows) && !c.burning {
                    tide.refract([x, y], stride, &mut uv, &mut top_color, &mut bottom_color);
                    if stride == 1 && detail.relief && pitch >= 9.0 && c.water_mu >= 32 {
                        tide.details([x, y], c, bounds, pane, &mut marine);
                        if frontier {
                            tide.reflections([x,y],bounds,atlas,pane,&mut glints);
                        }
                        if let Some(city)=detail.streets {
                            let shapes=countryside::littoral([x,y],c,city.surface_phase,
                                |dx,dy|grid.at(x,y,dx,dy).map(|(_,_,cell)|cell));
                            let coast=shapes[0].is_some();
                            for piece in shapes.into_iter().flatten(){
                                if !coast && currents.len()>=ocean::SHORE_QUOTA {break;}
                                let mut uv=atlas.uv(piece.frame);
                                if piece.flip[0]{uv.swap(0,2);}
                                if piece.flip[1]{uv.swap(1,3);}
                                let [l,t,r,b]=piece.rect;
                                if let Some(q)=(Drawing{
                                    bounds:[bounds[0]+l*pitch,bounds[1]+t*pitch,
                                            bounds[0]+r*pitch,bounds[1]+b*pitch],
                                    uv,color:[1.,1.,1.,piece.alpha],
                                }).clipped(pane){
                                    if coast {banks.offer([x,y],piece.frame,q);} else {currents.push(q);}
                                }
                            }
                        }
                    }
                }
            }
            if let Some(wash) = &mut wash {
                wash.sample(x-left, [x,y], c, key, top_color, bottom_color, bounds, pane, pitch);
            }
            if let Some(mut q) = (Drawing {
                bounds,
                uv,
                color: top_color,
            })
            .clipped(pane)
            {
                // Existing shader's top/bottom interpolation: adjust colors
                // along the same parameterization used for clipped UVs.
                let lerp = |screen_y: f32| {
                    let f = ((screen_y - bounds[1]) / (bounds[3] - bounds[1])).clamp(0., 1.);
                    std::array::from_fn::<_, 4, _>(|i| {
                        top_color[i] + (bottom_color[i] - top_color[i]) * f
                    })
                };
                [q.tr, q.tg, q.tb, q.ta] = lerp(q.y0);
                [q.br, q.bg, q.bb, q.ba] = lerp(q.y1);
                ground.push(q);
                if ground.len() == MAX_FRAME_QUADS - OVERLAY_QUOTA {
                    return ground;
                }
            }
            if let Some(streets) = detail.streets {
                if (detail.relief || key == StudioFrame::Woodland) && !streets.roofs.contains(&(x,y))
                    && !streets.ground.contains_key(&(x,y)) {
                    let breeze = detail.tide.map_or(0., |t| t.wind(x,y));
                    if let Some(mut o) = countryside::detail(streets.landscape_seed, [x,y], c, landmark_pitch, tree_odds, breeze) {
                        o.size_tiles = (o.size_tiles * landmark_pitch / pitch).min(4.9);
                        landmarks.offer([x, y], o);
                    }
                }
            } else if tree_odds > 0 && flora.len() < flora_limit && wooded(&c) {
                let h = (u32::from(x).wrapping_mul(0x9e37_79b1)
                    ^ u32::from(y).wrapping_mul(0x85eb_ca77))
                .wrapping_mul(0xc2b2_ae35);
                if ((h >> 16) as usize) < tree_odds {
                    let tree = if c.temp_d10 < 35 || (c.elevation_cm > 110 && h & 3 == 0) {
                        StudioFrame::Spire
                    } else if c.soil_moisture_mu > 520 && (h >> 4) & 3 != 0 {
                        StudioFrame::Willow
                    } else {
                        StudioFrame::Oak
                    };
                    let drift = detail.tide.map_or(0., |t| t.wind(x, y));
                    let o = StudioOverlay {
                        frame: tree,
                        motion: None,
                        moving: false,
                        phase: 0,
                        feet: [
                            f32::from(x) + 0.32 + ((h >> 6) & 15) as f32 * 0.024,
                            f32::from(y) + 0.59 + ((h >> 12) & 15) as f32 * 0.022,
                        ],
                        size_tiles: 1.33 + 0.027 * (h & 15) as f32 + drift,
                        facing_left: h & 1 == 1,
                        tint: color,
                        stable_id: (1u64 << 63) | (u64::from(y) << 16) | u64::from(x),
                    };
                    if let Some(q) = world_sprite(atlas, origin, pitch, pane, side, o) {
                        flora.push(q);
                    }
                }
            }
        }
    }
    // Bind blossom indices only after thinning, in the final depth order.
    for ([x,y], mut o) in landmarks.finish() {
        let crown = detail.garden.as_ref()
            .filter(|_| stride == 1 && detail.relief)
            .and_then(|g| g.blossom(flora.len(), [x,y], grid.get(x,y)?, &mut o));
        if let Some(q) = world_sprite(atlas, origin, pitch, pane, side, o) {
            if let Some(crown) = crown { crowns.push(crown); }
            flora.push(q);
        }
    }
    if let Some(wash) = wash { wash.append(&mut ground); }
    silt.truncate((MAX_FRAME_QUADS - OVERLAY_QUOTA).saturating_sub(ground.len()));
    ground.extend(silt);
    banks.append(currents,glints,&mut ground);
    marine.truncate((MAX_FRAME_QUADS - OVERLAY_QUOTA - 512).saturating_sub(ground.len()));
    ground.extend(marine);
    if detail.relief {
        crate::relief_shading::append(
            side,
            camera,
            pane,
            MAX_FRAME_QUADS - OVERLAY_QUOTA,
            &mut get,
            &mut ground,
        );
    }
    if let Some(paths) = detail.paths {
        if ground.len() + crate::road_art::MAX_QUADS <= MAX_FRAME_QUADS - OVERLAY_QUOTA {
            crate::road_art::append(
                side,
                camera,
                pane,
                paths.edges().map(|edge| (edge.from, edge.to, edge.passes)),
                &mut get,
                &mut ground,
            );
        }
    }
    if !detail.bridges.is_empty()
        && ground.len() + crate::footbridge_art::MAX_QUADS <= MAX_FRAME_QUADS - OVERLAY_QUOTA
    {
        crate::footbridge_art::append(
            side,
            camera,
            pane,
            detail.bridges.iter().copied(),
            &mut get,
            &mut ground,
        );
    }
    if let Some(streets) = detail.streets {
        // Civic and player-tended plots are both below living actors.
        ground.extend(streets.plots.iter().copied().take(10_750usize.saturating_sub(ground.len())));
        for (&(x,y), &(key,alpha,stone)) in &streets.ground {
            if ground.len() >= 10_750 { break; }
            let l=origin[0]+f32::from(x)*pitch;
            let t=origin[1]+f32::from(y)*pitch;
            if let Some(q) = (Drawing {
                bounds:[l,t,l+pitch,t+pitch],
                uv:atlas.uv(key),
                color:architecture::paving(key, alpha, grid.get(x, y), stone),
            }).clipped(pane) { ground.push(q); }
        }
    }
    if !frontier && pitch < MIN_SPRITE_PITCH {
        return ground;
    }
    let quota = if frontier { 12_550usize.saturating_sub(ground.len()).min(3600) } else { OVERLAY_QUOTA };
    let mut sprites = Vec::new();
    let mut equipped = std::collections::BTreeMap::new();
    let mut dressed = std::collections::BTreeMap::new();
    let mut annexes = std::collections::BTreeMap::new();
    let scan_limit = if frontier { usize::MAX } else { OVERLAY_SCAN };
    for mut o in overlays.into_iter().take(scan_limit) {
        let equipment = detail.streets.and_then(|s| s.gear.get(&o.stable_id));
        if let Some(crate::presentation::settlement::Gear::Infantry{pose,..}) = equipment {
            pose.position(&mut o);
        }
        if let Some(q) = world_sprite(atlas, origin, pitch, pane, side, o) {
            if let Some(gear) = equipment {
                equipped.insert(o.stable_id, (o,*gear));
            }
            if let Some(&look) = detail.streets.and_then(|s| s.uniforms.get(&o.stable_id)) {
                dressed.insert(o.stable_id, (o, look));
            }
            if let Some(&extra) = detail.streets.and_then(|s| s.architecture.get(&o.stable_id)) {
                annexes.insert(o.stable_id, (o, extra));
            }
            sprites.push(q);
        }
        if sprites.len() == quota && !frontier {
            break;
        }
    }
    let all_admitted = sprites.len() <= quota;
    if !all_admitted {
        // Never spend the whole allowance on the first settlement. Preserve
        // halls and active voyages, then decimate ordinary offers by stable ID.
        sprites.select_nth_unstable_by_key(quota, |&(_, id, _)| {
            let important = matches!(id >> 60, 2 | 5 | 6 | 14)
                || matches!(equipped.get(&id),Some((_,crate::presentation::settlement::Gear::Infantry{..})));
            (!important, id.wrapping_mul(0x9e37_79b9_7f4a_7c15))
        });
        sprites.truncate(quota);
    }
    let remaining = quota - sprites.len();
    flora.truncate(remaining);
    // Drop emitters whose trees lost their slots to residents.
    crowns.truncate(crowns.partition_point(|c| c.index < flora.len()));
    flora.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    // Front courtyards overlap the rear pair of five founders. Raise their
    // draw priority without moving the contact points or the cast shadows.
    let depth = |feet: f32, id: u64| {
        if frontier && id >> 60 == 3 { feet + 0.3 * pitch } else { feet }
    };
    sprites.sort_by(|a, b| depth(a.0, a.1).total_cmp(&depth(b.0, b.1)).then(a.1.cmp(&b.1)));
    // Flatten the actual atlas silhouette about its foot, retaining the
    // clipped UV span. Shadows only consume spare sprite slots. In particular
    // a crowded settlement can never discard a person to admit a shadow.
    if detail.relief && detail.tide.is_some() && pitch >= 15.0 {
        let mut budget = (remaining - flora.len()).min(if frontier { 512 } else { 160 });
        let mut feet_in_shadow = std::collections::BTreeSet::new();
        for &(feet, id, q) in sprites.iter().chain(&flora) {
            if budget == 0 {
                break;
            }
            if frontier && id >> 60 == 5 && stride == 1 {
                if let Some(tide)=detail.tide{
                    for band in tide.mirror(&q,feet,&grid,origin,pitch,pane).into_iter().flatten().take(budget) {
                        ground.push(band);
                        budget-=1;
                    }
                }
                continue;
            }
            if frontier && id >> 60 == 3 {
                let area = (((q.x0 + q.x1) / pitch).round() as i32, (feet * 2. / pitch).round() as i32);
                if !feet_in_shadow.insert(area) { continue; }
            }
            let (reach, offset, alpha) = match id >> 60 {
                2 | 12 => (0.25, 0.14, 0.39), // settlement
                14 => (0.19, 0.09, 0.46), // wagons
                3 if frontier => (0.22, 0.055, 0.29),
                3 => (0.32, 0.045, 0.40), // inhabitant
                8 => (0.30, 0.13, 0.35), // tree
                _ => continue,
            };
            let d = offset * pitch;
            let shadow = Drawing {
                bounds: [q.x0+d, feet+(feet-q.y1)*reach, q.x1+d, feet+(feet-q.y0)*reach],
                uv: [q.u0,q.v1,q.u1,q.v0],
                color: [0.035,0.08,0.16,alpha],
            };
            if let Some(s) = shadow.clipped(pane) {
                ground.push(s);
                budget -= 1;
            }
        }
    }
    // Fund both layers only from spare slots, after people and their shadows.
    let garden = match (detail.garden.as_ref(), detail.streets) {
        (Some(garden), Some(streets)) if stride == 1 && detail.relief => {
            let spare = 12_550usize.saturating_sub(ground.len() + flora.len() + sprites.len());
            garden.draw(streets, [left, top, right, bottom], spare, &mut crowns, |x, y| grid.get(x, y))
        }
        _ => Default::default(),
    };
    ground.extend(garden.rooted);
    ground.extend(flora.into_iter().map(|(_, _, q)| q));
    // Keep the interactive inhabitants readable even at the foot of a canopy.
    ground.extend(garden.airborne);
    let mut fittings = 700;
    let mut standards = Vec::new();
    // Soldiers cross roads and courtyards. At city scale they should stay
    // above adjacent roof sprites and the crowds, including on a march north.
    let mut ranks=Vec::new();
    if frontier && !equipped.is_empty() {
        sprites.retain(|s|{
            if matches!(equipped.get(&s.1),Some((_,crate::presentation::settlement::Gear::Infantry{..}))){
                ranks.push(*s);
                false
            }else{true}
        });
    }
    // Optional annexes draw only for surviving buildings, from space left
    // after reserving every actor and all 700 equipment and clothing slots.
    let mut trim = 12_550usize.saturating_sub(ground.len() + sprites.len() + ranks.len()).min(96);
    let stage = figures::Stage { atlas, pane, pitch, origin };
    let leaders = ranks.iter().filter(|s| matches!(equipped.get(&s.1),
        Some((_,crate::presentation::settlement::Gear::Infantry{commander:true,..})))).count();
    let mut reserve = battle::Reserve::new(ranks.len(), leaders);
    // Ranks paint last. Keep their clothes ahead of optional accessories
    // while preserving the existing 200 clothing and 320 weapon budgets.
    let mut tailoring = 200;
    let mut badges = dressed.values().filter(|(_, l)| l.distinguished()).take(24).count() * 7;
    for (_, id, q) in sprites.into_iter().chain(ranks) {
        if let Some(&(actor, look)) = dressed.get(&id).filter(|(_, l)| {
            fittings >= 327 && tailoring >= 7 + if l.distinguished() { 0 } else { badges }
        }) {
            if look.distinguished() { badges = badges.saturating_sub(7); }
            let start = ground.len();
            stage.draw(actor, look, &mut ground);
            let used = ground.len().saturating_sub(start + 1);
            fittings -= used;
            tailoring -= used;
        } else {
            ground.push(q);
        }
        if let Some(&(actor, extra)) = annexes.get(&id).filter(|_| trim >= 3) {
            let start = ground.len();
            extra.draw(actor, &stage, &mut ground);
            trim -= ground.len() - start;
        }
        if let Some(&(actor,gear))=equipped.get(&id) {
            if let crate::presentation::settlement::Gear::Parcel{goods,crop:[l,t,r,b]}=gear{
                if fittings<=320 {continue}
                let [u,v,a,z]=atlas.uv(goods);
                let du=(a-u)/INNER as f32;
                let dv=(z-v)/INNER as f32;
                let side=if actor.facing_left {1.} else {-1.};
                let size=actor.size_tiles*pitch;
                let x=origin[0]+actor.feet[0]*pitch+side*size*0.185;
                let y=origin[1]+actor.feet[1]*pitch-size*0.35;
                if let Some(load)=(Drawing{
                    bounds:[x-size*0.19,y-size*0.11,x+size*0.19,y+size*0.11],
                    uv:[u+l*du,v+t*dv,u+r*du,v+b*dv],color:[1.;4],
                }).clipped(pane) { ground.push(load); fittings-=1; }
                continue;
            }
            reserve.draw(&stage,actor,gear,&mut fittings,&mut ground,&mut standards);
        }
    }
    // Standards rise above the marching ranks, including the next row.
    ground.extend(standards);
    // Only when both residents survived clipping and the actor quota.
    if all_admitted && stride == 1 && detail.relief {
        if let Some(garden) = detail.garden {
            garden.greet(|id| dressed.get(&id).map(|(actor, _)| *actor), &mut ground);
        }
    }
    ground
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glaciated_alpine_ridge_has_two_faces_without_extra_packets() {
        let mut source = |x: u16, _: u16| Some(EntropyCell {
            material: eidolith::entropy::EntropyMaterial::Stone,
            elevation_cm: 1000 - 180 * i32::from(x.abs_diff(3)),
            ice_mu: 60,
            ..EntropyCell::default()
        });
        let grid = TerrainGrid::new(7, 1, [0, 0, 7, 7], &mut source);
        let tint = |x| art_shade(&grid, x, 3, grid.get(x, 3).unwrap());
        let (sun, shade) = (tint(2), tint(4));
        assert!(sun[0] > shade[0] + 0.35 && shade[2] > shade[0]);
        assert!(sun.into_iter().chain(shade).all(|v| (0.0..=1.).contains(&v)));
    }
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
    fn aligned_hillshade_preserves_water_and_reads_real_relief_near_and_far() {
        use eidolith::entropy::EntropyMaterial;
        let atlas = StudioAtlas::bake(52).unwrap();
        let source = |x: u16, y: u16| {
            Some(EntropyCell {
                material: EntropyMaterial::Stone,
                elevation_cm: if (62..=65).contains(&y) {
                    y as i32 * 4
                } else {
                    100 - ((x as i32 - 64).abs() * 4)
                },
                water_mu: if (62..=65).contains(&y) { 700 } else { 0 },
                ..Default::default()
            })
        };
        let far = Camera::fit(128, [512; 2]);
        let overview = build_studio_frame(128, far, [512; 2], Some(&atlas), source, []);
        assert!(!overview.is_empty() && overview.len() < MAX_FRAME_QUADS);
        assert!(overview.iter().all(|q| q.flags == STUDIO_TEXTURE_SELECTOR));
        let color_of = |qs: &[LumenQuadInstance], x: f32, y: f32| {
            qs.iter()
                .find(|q| q.x0 <= x && q.x1 > x && q.y0 <= y && q.y1 > y)
                .map(|q| (q.tr, q.tg, q.tb))
                .unwrap()
        };
        let west = color_of(&overview, 216., 216.).0;
        let east = color_of(&overview, 296., 216.).0;
        assert!(west > east + 0.12, "uphill face {west} / downhill {east}");
        assert_eq!(
            color_of(&overview, 216., 254.),
            color_of(&overview, 296., 254.)
        );
        let mut close = far;
        close.zoom_at(128, [512; 2], [256.; 2], 4.);
        let full = build_studio_frame(128, close, [512; 2], Some(&atlas), source, []);
        close.pan(128, [512; 2], [0., -3.]);
        let moved = build_studio_frame(128, close, [512; 2], Some(&atlas), source, []);
        let anchor = full.iter().find(|q| q.x0 == 240. && q.y0 == 176.).unwrap();
        let aligned = moved.iter().find(|q| q.x0 == 240. && q.y0 == 173.).unwrap();
        assert_eq!(
            (anchor.tr, anchor.br, anchor.u0, anchor.v0),
            (aligned.tr, aligned.br, aligned.u0, aligned.v0)
        );
        let clipped = moved.iter().find(|q| q.x0 == 240. && q.y0 == 0.).unwrap();
        let source_full = full.iter().find(|q| q.x0 == 240. && q.y0 == 0.).unwrap();
        assert!(
            (clipped.tr - (source_full.tr + (source_full.br - source_full.tr) * 3. / 16.)).abs()
                < 1e-4
        );
    }

    #[test]
    fn maximum_zoom_clips_washes_to_the_screen_and_to_real_cells() {
        use crate::presentation::settlement::Streets;
        use eidolith::entropy::EntropyMaterial;
        let atlas = StudioAtlas::bake(420).unwrap();
        let streets = Streets::default();
        let side = 64;
        let first_mask = (crate::studio::COLUMNS - 1) as f32 / crate::studio::COLUMNS as f32;
        for pane in [[420, 820], [1024, 1000]] {
            for tile in [[0, 0], [0, side - 1], [side - 1, 0], [side - 1, side - 1]] {
                let mut cam = Camera::explore(side, pane);
                cam.focus(side, pane, tile, Some(0.2));
                let [ox, oy] = cam.origin(pane);
                let extent = f32::from(side) * cam.pitch();
                let packet = build_studio_frame_with_relief(
                    side,
                    cam,
                    pane,
                    Some(&atlas),
                    GroundDetail {
                        streets: Some(&streets),
                        garden: None,
                        tide: None,
                        relief: true,
                        paths: None,
                        bridges: &[],
                    },
                    |x, y| {
                        assert!(x < side && y < side);
                        Some(EntropyCell {
                            material: if (x ^ y) & 1 == 0 {
                                EntropyMaterial::Sand
                            } else {
                                EntropyMaterial::Soil
                            },
                            ..Default::default()
                        })
                    },
                    [],
                );
                let mut count = 0;
                for q in packet
                    .iter()
                    .filter(|q| q.flags == STUDIO_TEXTURE_SELECTOR && q.u0 >= first_mask)
                {
                    assert!(q.x0 >= ox.max(0.) && q.x1 <= (ox + extent).min(f32::from(pane[0])));
                    assert!(q.y0 >= oy.max(0.) && q.y1 <= (oy + extent).min(f32::from(pane[1])));
                    assert!(q.u1 <= 1. && q.v0 >= 0. && q.v1 <= 1.);
                    assert!(q.x0 < q.x1 && q.y0 < q.y1 && q.u0 < q.u1 && q.v0 < q.v1);
                    count += 1;
                }
                assert!(count > 0, "no visible borders for {tile:?} on {pane:?}");
            }
        }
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

#[cfg(test)]
mod native_silt_bank_tests {
    use super::*;
    use eidolith::entropy::EntropyMaterial::Sand;

    #[test]
    fn only_exposed_settled_silt_reaches_bank_quads() {
        let pane = [512, 512];
        let camera = Camera::fit(32, pane);
        let atlas = StudioAtlas::bake(9181).unwrap();
        let draw = |settled, suspended, bank_water, neighbor_water, ice, enabled| {
            build_studio_frame_with_relief(
                32,
                camera,
                pane,
                Some(&atlas),
                GroundDetail {
                    streets: None,
                    garden: None,
                    tide: None,
                    relief: enabled,
                    paths: None,
                    bridges: &[],
                },
                |x, y| {
                    Some(EntropyCell {
                        material: Sand,
                        deposited_sediment_mu: if (x, y) == (16, 16) { settled } else { 0 },
                        sediment_suspended_mu: if (x, y) == (16, 16) { suspended } else { 0 },
                        water_mu: match (x, y) {
                            (16, 16) => bank_water,
                            (16, 15) => neighbor_water,
                            _ => 0,
                        },
                        ice_mu: if (x, y) == (16, 16) { ice } else { 0 },
                        ..EntropyCell::default()
                    })
                },
                std::iter::empty(),
            )
        };
        let before = draw(0, 24, 0, 80, 0, true);
        assert_eq!(before, draw(0, 0, 0, 80, 0, true));
        let after = draw(24, 0, 0, 80, 0, true);
        let added: Vec<_> = after.iter().filter(|q| !before.contains(q)).collect();
        assert_eq!(after.len(), before.len() + 2);
        assert!(before.iter().all(|q| after.contains(q)));
        assert_eq!(added.len(), 2);
        assert!(added.iter().all(|q| q.flags == 0
            && q.x0 >= 256.0
            && q.x1 <= 272.0
            && q.y0 >= 256.0
            && q.y1 < 261.0));
        for (bank_water, neighbor_water, ice) in [(24, 80, 0), (0, 0, 0), (0, 80, 1), (0, 350, 0)] {
            assert_eq!(
                draw(24, 0, bank_water, neighbor_water, ice, true),
                draw(0, 0, bank_water, neighbor_water, ice, true)
            );
        }
        assert_eq!(draw(24, 0, 0, 80, 0, false), draw(0, 0, 0, 80, 0, false));
    }
}
