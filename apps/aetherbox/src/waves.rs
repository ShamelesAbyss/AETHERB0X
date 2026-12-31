//! Read-only top-down water surface presentation. Phase is a display input;
//! live ENTROPY head supplies an orientation cue, not measured velocity.
use crate::view::{Camera, MAX_FRAME_QUADS};
use eidolith::{
    entropy::EntropyCell, lumen_aion::LumenQuadInstance,
    worldforge::cosmogenesis::descriptor::hash_domain,
};

pub const MAX_WAVE_QUADS: usize = 224;
const WET_CONTACT: u32 = 24;
const MIN_PITCH: f32 = 3.5;
const WATER_BLUE: [f32; 3] = [0.57, 0.79, 0.91];
const EDGE_BLUE: [f32; 3] = [0.71, 0.89, 0.96];

#[derive(Clone, Copy)]
enum Face {
    North,
    East,
    South,
    West,
}
const CARDINALS: [(Face, i32, i32); 4] = [
    (Face::North, 0, -1),
    (Face::East, 1, 0),
    (Face::South, 0, 1),
    (Face::West, -1, 0),
];

fn clear(c: EntropyCell) -> bool {
    c.ice_mu == 0 && c.lava_mu == 0 && !c.burning
}
fn liquid(c: EntropyCell) -> bool {
    clear(c) && c.water_mu >= WET_CONTACT
}
fn head(c: EntropyCell) -> i64 {
    i64::from(c.elevation_cm) * 10 + i64::from(c.water_mu)
}
fn unit(h: u64) -> f32 {
    (h as u16) as f32 / 65536.0
}

/// Add bounded flag-0 LUMEN quads. The callback reads the same authoritative
/// cells used to draw ground; marks never borrow tiles from a coarse sample.
pub fn append_waves(
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    phase_s: f32,
    mut get: impl FnMut(u16, u16) -> Option<EntropyCell>,
    out: &mut Vec<LumenQuadInstance>,
) -> usize {
    let pitch = camera.pitch();
    let start = out.len();
    let limit = start + MAX_WAVE_QUADS.min(MAX_FRAME_QUADS.saturating_sub(start));
    if side == 0
        || pane.contains(&0)
        || !phase_s.is_finite()
        || !pitch.is_finite()
        || pitch < MIN_PITCH
        || start >= limit
    {
        return 0;
    }
    let origin = camera.origin(pane);
    if origin.iter().any(|v| !v.is_finite()) {
        return 0;
    }
    let end = i32::from(side);
    let range = |i: usize| {
        let a = (-origin[i] / pitch).floor().clamp(0.0, f32::from(side)) as i32;
        let b = ((f32::from(pane[i]) - origin[i]) / pitch)
            .ceil()
            .clamp(0.0, f32::from(side)) as i32;
        (a, b)
    };
    let ((x0, x1), (y0, y1)) = (range(0), range(1));
    let span = (x1 - x0).max(y1 - y0);
    let stride = ((span + 43) / 44).max(if pitch < 7.0 {
        4
    } else if pitch < 12.0 {
        2
    } else {
        1
    });
    // Align to on-map coordinates rather than viewport pixels so pan does
    // not reroll a mark or the sampling lattice. Check precisely each cell.
    let aligned = |a: i32, b: i32| ((a + stride - 1) / stride * stride..b).step_by(stride as usize);
    let mut at = |x: i32, y: i32| {
        if x >= 0 && x < end && y >= 0 && y < end {
            get(x as u16, y as u16)
        } else {
            None
        }
    };
    for y in aligned(y0, y1) {
        for x in aligned(x0, x1) {
            if out.len() >= limit {
                return out.len() - start;
            }
            let Some(c) = at(x, y).filter(|c| liquid(*c)) else {
                continue;
            };
            let key = hash_domain(0x4142_5857, 0x5741_5645, 0, x, y, 0);
            let mut shore = None;
            let mut downhill = None;
            let mut best_drop = 12;
            for (face, dx, dy) in CARDINALS {
                let Some(n) = at(x + dx, y + dy) else {
                    continue;
                };
                if clear(n) && n.water_mu < WET_CONTACT && shore.is_none() {
                    shore = Some(face);
                }
                if liquid(n) {
                    let drop = head(c) - head(n);
                    if drop > best_drop {
                        best_drop = drop;
                        downhill = Some(face);
                    }
                }
            }
            let deep = (c.water_mu.saturating_sub(WET_CONTACT) as f32 / 1000.0).clamp(0.0, 1.0);
            // Two broad visual rates: shallow shoreline ripples and sparse
            // deep-water whitecaps. Neither consumes nor transfers water.
            let drift = if deep < 0.3 { 0.31 } else { 0.58 };
            let cycle = (phase_s.rem_euclid(65536.0) * drift + unit(key) * 7.0).fract();
            let pulse = (std::f32::consts::PI * cycle).sin().max(0.0);
            let tile = [origin[0] + x as f32 * pitch, origin[1] + y as f32 * pitch];
            if let Some(face) = shore {
                // The contact strip stays wholly inside the sampled liquid.
                let thin = (0.054 + 0.035 * deep).max(0.75 / pitch);
                let retreat = 0.03 + 0.09 * cycle;
                let lead = 0.03 + 0.16 * unit(key >> 16);
                let trail = 1.0 - lead * 0.65;
                let r = match face {
                    Face::North => [lead, retreat, trail, retreat + thin],
                    Face::East => [1.0 - retreat - thin, lead, 1.0 - retreat, trail],
                    Face::South => [lead, 1.0 - retreat - thin, trail, 1.0 - retreat],
                    Face::West => [retreat, lead, retreat + thin, trail],
                };
                push(
                    out,
                    pane,
                    tile,
                    pitch,
                    r,
                    EDGE_BLUE,
                    (0.12 + 0.18 * pulse) * (0.65 + 0.35 * deep),
                );
            } else if pitch >= 7.0 && deep > 0.08 && (key >> 48) % 5 == 0 {
                // Use the steepest live wet-neighbor head only to orient
                // a crest. Still water uses a visually consistent breeze.
                let minor = 0.29 + 0.40 * unit(key >> 16);
                let offset = 0.12 + 0.45 * cycle;
                let thin = (0.045 + 0.028 * deep).max(0.65 / pitch);
                let len = 0.25 + 0.20 * deep;
                let hrect = |s: f32| [minor - 0.16, s, minor - 0.16 + len, s + thin];
                let vrect = |s: f32| [s, minor - 0.16, s + thin, minor - 0.16 + len];
                let r = match downhill {
                    Some(Face::North) => hrect(1.0 - offset - thin),
                    Some(Face::South) => hrect(offset),
                    Some(Face::West) => vrect(1.0 - offset - thin),
                    Some(Face::East) => vrect(offset),
                    None => hrect(offset),
                };
                push(
                    out,
                    pane,
                    tile,
                    pitch,
                    r,
                    WATER_BLUE,
                    pulse * (0.09 + 0.20 * deep),
                );
            }
        }
    }
    out.len() - start
}

fn push(
    out: &mut Vec<LumenQuadInstance>,
    pane: [u16; 2],
    tile: [f32; 2],
    pitch: f32,
    [l, t, r, b]: [f32; 4],
    [red, green, blue]: [f32; 3],
    alpha: f32,
) {
    let x0 = (tile[0] + pitch * l.clamp(0.0, 1.0)).max(0.0);
    let y0 = (tile[1] + pitch * t.clamp(0.0, 1.0)).max(0.0);
    let x1 = (tile[0] + pitch * r.clamp(0.0, 1.0)).min(f32::from(pane[0]));
    let y1 = (tile[1] + pitch * b.clamp(0.0, 1.0)).min(f32::from(pane[1]));
    if x0 >= x1 || y0 >= y1 || alpha <= 0.001 {
        return;
    }
    out.push(LumenQuadInstance {
        x0,
        y0,
        x1,
        y1,
        u0: 0.0,
        v0: 0.0,
        u1: 1.0,
        v1: 1.0,
        tr: red,
        tg: green,
        tb: blue,
        ta: alpha,
        br: red,
        bg: green,
        bb: blue,
        ba: alpha,
        flags: 0,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    const PANE: [u16; 2] = [500, 460];
    fn coast(x: u16, _y: u16) -> Option<EntropyCell> {
        Some(EntropyCell {
            water_mu: if x >= 16 { 480 } else { 0 },
            elevation_cm: if x >= 16 { -48 } else { 14 },
            ..EntropyCell::default()
        })
    }
    fn collect(
        cam: Camera,
        phase: f32,
        get: impl FnMut(u16, u16) -> Option<EntropyCell>,
    ) -> Vec<LumenQuadInstance> {
        let mut v = Vec::new();
        append_waves(32, cam, PANE, phase, get, &mut v);
        v
    }

    #[test]
    fn coast_moves_but_contact_never_leaves_actual_water_or_draws_on_ice() {
        let cam = Camera::fit(32, PANE);
        let a = collect(cam, 0.2, coast);
        let b = collect(cam, 0.9, coast);
        assert!(!a.is_empty());
        assert_ne!(a, b);
        let shore = cam.origin(PANE)[0] + 16.0 * cam.pitch();
        assert!(a
            .iter()
            .any(|q| q.tr == EDGE_BLUE[0] && q.x0 >= shore && q.x1 <= shore + cam.pitch()));
        assert!(a.iter().all(|q| q.flags == 0
            && q.x0 >= shore
            && q.y0 >= 0.0
            && q.x1 <= PANE[0] as f32
            && q.y1 <= PANE[1] as f32));
        assert!(collect(cam, 0.2, |_, _| Some(EntropyCell::default())).is_empty());
        assert!(collect(cam, 0.2, |x, y| coast(x, y).map(|mut c| {
            c.ice_mu = 1;
            c
        }))
        .is_empty());
    }

    #[test]
    fn camera_pan_translates_same_world_contact_and_budget_bounds_fetches() {
        let mut cam = Camera::fit(32, PANE);
        cam.zoom_at(32, PANE, [250.0, 230.0], 2.0);
        let a = collect(cam, 3.0, coast);
        let o = cam.origin(PANE);
        cam.pan(32, PANE, [70.0, -39.0]);
        let p = cam.origin(PANE);
        let b = collect(cam, 3.0, coast);
        let qa = a
            .iter()
            .find(|q| q.tr == EDGE_BLUE[0] && q.y0 > 150.0 && q.y1 < 260.0)
            .unwrap();
        assert!(b.iter().any(|qb| qb.tr == qa.tr
            && qb.ta == qa.ta
            && (qb.x0 - p[0] - (qa.x0 - o[0])).abs() < 0.001
            && (qb.y0 - p[1] - (qa.y0 - o[1])).abs() < 0.001));
        let large = [1080, 1200];
        let mut fetches = 0;
        let mut out = Vec::new();
        let n = append_waves(
            128,
            Camera::fit(128, large),
            large,
            0.5,
            |_, _| {
                fetches += 1;
                Some(EntropyCell {
                    water_mu: 2100,
                    ..EntropyCell::default()
                })
            },
            &mut out,
        );
        assert!(n > 0 && n <= MAX_WAVE_QUADS);
        assert!(fetches < 12_000);
    }
}
