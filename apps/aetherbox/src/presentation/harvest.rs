// SPDX-License-Identifier: Apache-2.0
//! The Harvest Fair is a view of a paid crop receipt. No festival clock,
//! synthetic residents, additional food credit or new save section.
use crate::{
    crop_plots::CropEvent,
    studio::{StudioAtlas, StudioFrame},
    studio_view::Drawing,
    view::{Camera, MAX_FRAME_QUADS},
    World,
};
use eidolith::lumen_aion::LumenQuadInstance as Quad;

/// A recent delivery, named by the exact plot that was consumed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fair {
    pub town: u32,
    pub center: [u16; 2],
    pub field: [u16; 2],
    pub tick: u64,
    pub food: u16,
    pub plot: u64,
}

impl Fair {
    pub fn caption(&self, world: &World) -> String {
        let name = world
            .town_name(self.town)
            .unwrap_or_else(|| format!("Town #{}", self.town));
        format!("Harvest Fair · {name} raised lanterns after the field at {}, {} brought in {} food on tick {}.", self.field[0], self.field[1], self.food, self.tick)
    }
}

// First fortnight of each 64-tick season. Let the lanterns stay up for
// 24 ticks after a good crop. A busy city can extend the festivities,
// but without a fresh credit even a city full of mature plots stays dark.
const SEASON: u64 = 64;
const OPEN: u64 = 14;
const DURATION: u64 = 24;
fn active(w: &World) -> impl Iterator<Item = Fair> + '_ {
    // The world's chronological crop ring has 48 entries even in a very
    // old world. Town IDs index immutable hall sites directly.
    w.crop_receipts()
        .rev()
        .take(48)
        .take_while(|r| w.tick().saturating_sub(r.tick) < DURATION)
        .filter(|r| {
            r.event == CropEvent::Harvested
                && r.food >= 6
                && r.tick <= w.tick()
                && r.tick % SEASON < OPEN
        })
        .filter_map(|r| {
            let t = w
                .civilizations()
                .towns()
                .get(r.town.checked_sub(1)? as usize)?;
            if t.id != r.town || t.residents == 0 {
                return None;
            }
            let c = w.cell(t.x, t.y)?;
            if c.burning || c.lava_mu > 0 || c.water_mu >= 32 || c.ice_mu > 0 {
                return None;
            }
            Some(Fair {
                town: t.id,
                center: [t.x, t.y],
                field: r.tile.into(),
                tick: r.tick,
                food: r.food,
                plot: r.id,
            })
        })
}

pub fn latest(w: &World) -> Option<Fair> {
    active(w).next()
}
pub fn at(w: &World, town: u32) -> Option<Fair> {
    active(w).find(|fair| fair.town == town)
}

const VENUES: usize = 3;
const QUADS: usize = 64;

/// Amber paper lanterns, village colors and drifting chaff. Reserve a
/// whole string before drawing any of it, even under packet pressure.
pub(super) fn append(
    w: &World,
    atlas: &StudioAtlas,
    camera: Camera,
    pane: [u16; 2],
    progress: f32,
    out: &mut Vec<Quad>,
) {
    let p = camera.pitch();
    if pane.contains(&0) || p < 10. || !p.is_finite() || !progress.is_finite() {
        return;
    }
    let [ox, oy] = camera.origin(pane);
    let mut seen = [0; VENUES];
    let mut count = 0;
    for fair in active(w) {
        if count == VENUES || out.len() + QUADS > MAX_FRAME_QUADS {
            break;
        }
        if seen.contains(&fair.town) {
            continue;
        }
        let [x, y] = fair.center.map(|v| f32::from(v) + 0.5);
        let (cx, cy) = (ox + x * p, oy + y * p);
        if cx < -1.4 * p
            || cx > f32::from(pane[0]) + 1.4 * p
            || cy < -0.5 * p
            || cy > f32::from(pane[1]) + 2. * p
        {
            continue;
        }
        seen[count] = fair.town;
        count += 1;

        let [u, v, s, t] = atlas.uv(StudioFrame::Tuft);
        // The soft light mask is in the lower-left quarter of this tile.
        let halo = [u, (v + t) * 0.5, (u + s) * 0.5, t];
        let mut paint = |x: f32, y: f32, width: f32, height: f32, color: [f32; 4], glow: bool| {
            let (a, b) = (cx + x * p, cy + y * p);
            let (r, h) = ((width * p * 0.5).max(0.5), (height * p * 0.5).max(0.5));
            let bounds = [a - r, b - h, a + r, b + h];
            let uv = if glow { halo } else { [0.; 4] };
            if let Some(mut q) = (Drawing { bounds, uv, color }).clipped(pane) {
                if !glow {
                    q.flags = 0;
                }
                out.push(q);
            }
        };
        let age = (w.tick() - fair.tick) as f32 + progress.clamp(0., 1.);
        let fade = ((DURATION as f32 - age) * 0.25).clamp(0., 1.);
        let phase = (w.tick() % 64) as f32 + progress.clamp(0., 1.) + (fair.town % 7) as f32;
        let rope = |x: f32| -0.93 - 0.38 * x * x;
        let bark = [0.24, 0.12, 0.11, fade];
        let honey = [1., 0.78, 0.26, fade];
        let [r, g, b] =
            super::settlement::colors(w.civilizations().towns()[fair.town as usize - 1].culture);
        for x in [-0.8, 0.8] {
            paint(x, -0.47, 0.046, 1.57, bark, false);
            paint(x, -1.25, 0.088, 0.074, honey, false);
        }
        for n in -8..=8 {
            let x = n as f32 * 0.1;
            paint(x, rope(x), 0.105, 0.032, bark, false);
        }
        for n in -2..=2 {
            let x = n as f32 * 0.32;
            let wave = (phase * std::f32::consts::TAU / 16. + x * 2.).sin();
            let y = rope(x) + 0.16;
            let lantern = if n % 2 == 0 {
                [1., 0.31, 0.12, fade]
            } else {
                [r, g, b, fade]
            };
            let dx = x + 0.032 * wave;
            paint(x, y - 0.11, 0.019, 0.14, bark, false);
            paint(dx, y, 0.55, 0.56, [1., 0.66, 0.13, 0.55 * fade], true);
            paint(dx, y, 0.112, 0.245, bark, false);
            paint(dx, y, 0.172, 0.184, lantern, false);
            paint(
                dx,
                y,
                0.092,
                0.152,
                [1., 0.87 + 0.1 * wave, 0.44, fade],
                false,
            );
            paint(dx + 0.016 * wave, y + 0.165, 0.028, 0.082, honey, false);
        }
        if p >= 21. {
            for i in 0..10 {
                let k = i as f32;
                let fall = (phase / 16. + k * 0.37).fract();
                let x = 0.92 * (k * 2.4).sin() + 0.16 * (fall * 7. + k).cos();
                paint(
                    x,
                    fall * 1.9 - 1.6,
                    0.043,
                    0.026,
                    [1., 0.85, 0.32, fade * (1. - fall)],
                    false,
                );
            }
        }
    }
}
