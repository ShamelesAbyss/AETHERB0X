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
const SHALLOW_MAX_MU: u32 = 120;
const SHALLOW_ARC_PITCH: f32 = 12.0;
const WATER_BLUE: [f32; 3] = [0.57, 0.79, 0.91];
const EDGE_BLUE: [f32; 3] = [0.71, 0.89, 0.96];
const RUNOFF_MIN_PITCH: f32 = 15.0;
const RUNOFF_MIN_STEP_CM: i64 = 30;
const RUNOFF_MIN_HEAD_DROP: i64 = 160;
const RUNOFF_BODY: [f32; 3] = [0.38, 0.74, 0.86];
const RUNOFF_FOAM: [f32; 3] = [0.76, 0.93, 0.95];

#[derive(Clone, Copy, PartialEq, Eq)]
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
impl Face {
    fn opposite(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::East => Self::West,
            Self::South => Self::North,
            Self::West => Self::East,
        }
    }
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
            let mut shore: Option<(Face, bool)> = None;
            let mut downhill = None;
            let mut best_drop = 12;
            let mut runoff = None;
            let mut runoff_drop = RUNOFF_MIN_HEAD_DROP;
            for (face, dx, dy) in CARDINALS {
                let Some(n) = at(x + dx, y + dy) else {
                    continue;
                };
                if clear(n) && n.water_mu < WET_CONTACT {
                    let genuine_bank = n.water_mu == 0 && n.material.is_solid();
                    if shore.is_none() || (genuine_bank && shore.is_some_and(|(_, dry)| !dry)) {
                        shore = Some((face, genuine_bank));
                    }
                }
                if liquid(n) {
                    let drop = head(c) - head(n);
                    if drop > best_drop {
                        best_drop = drop;
                        downhill = Some(face);
                    }
                    let step = i64::from(c.elevation_cm) - i64::from(n.elevation_cm);
                    if pitch >= RUNOFF_MIN_PITCH && step >= RUNOFF_MIN_STEP_CM && drop > runoff_drop
                    {
                        runoff_drop = drop;
                        runoff = Some((face, dx, dy));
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
            if let Some((face, dx, dy)) = runoff {
                if limit - out.len() >= 3 {
                    let foot = [
                        origin[0] + (x + dx) as f32 * pitch,
                        origin[1] + (y + dy) as f32 * pitch,
                    ];
                    let phase =
                        (f64::from(phase_s) * 0.76 + f64::from(unit(key))).rem_euclid(1.0) as f32;
                    runoff_marks(out, pane, [tile, foot], pitch, face, phase);
                    if out.len() >= limit {
                        continue;
                    }
                }
            }
            if let Some((face, genuine_bank)) = shore {
                if genuine_bank && pitch >= SHALLOW_ARC_PITCH && limit - out.len() >= 3 {
                    // A shallow breaker can reach the neighboring deeper
                    // pocket without cracking at the tile or depth boundary.
                    // Both sides agree on the selected dry face and rule.
                    let horizontal = matches!(face, Face::North | Face::South);
                    let (tx, ty) = if horizontal { (1, 0) } else { (0, 1) };
                    let matched = [-1, 1].map(|offset| {
                        if stride != 1 {
                            return false;
                        }
                        let (nx, ny) = (x + offset * tx, y + offset * ty);
                        at(nx, ny).is_some_and(|n| {
                            liquid(n) && c.water_mu.min(n.water_mu) < SHALLOW_MAX_MU
                        }) && CARDINALS.iter().find_map(|&(side, dx, dy)| {
                            at(nx + dx, ny + dy)
                                .filter(|&bank| {
                                    clear(bank) && bank.water_mu == 0 && bank.material.is_solid()
                                })
                                .map(|_| side)
                        }) == Some(face)
                    });
                    if matched.into_iter().any(|m| m) {
                        let normal = if horizontal { y } else { x };
                        let line_key =
                            hash_domain(0x4142_5857, 0x464f_414d, face as u64, normal, 0, 0);
                        let tangent = if horizontal { x } else { y };
                        let phase =
                            (f64::from(phase_s) * 0.31).rem_euclid(1.0) as f32 + unit(line_key);
                        // Use the grid expression for both sides of every
                        // join. Adding pitch to a rounded screen origin can
                        // disagree by an ULP after a fractional camera pan.
                        let far = [
                            origin[0] + (x + 1) as f32 * pitch,
                            origin[1] + (y + 1) as f32 * pitch,
                        ];
                        stitched_crest(out, pane, [tile, far], face, matched, tangent, phase);
                        continue;
                    }
                    if c.water_mu < SHALLOW_MAX_MU {
                        shallow_arc(out, pane, tile, pitch, face, c.water_mu, cycle, key);
                        continue;
                    }
                }
                // The contact strip stays wholly inside the sampled liquid.
                let thin = (0.054 + 0.035 * deep).max(0.75 / pitch);
                let retreat = 0.03 + 0.09 * cycle;
                let lead = 0.03 + 0.16 * unit(key >> 16);
                let trail = 1.0 - lead * 0.65;
                let r = coast_rect(face, lead, trail, retreat, retreat + thin);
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

// l/r are monotonically increasing in the shoreline tangent; c/d are
// inward from the real dry contact. Every generated local rect remains inside
// its wet tile (push also clips against the actual viewport).
fn coast_rect(face: Face, l: f32, r: f32, c: f32, d: f32) -> [f32; 4] {
    match face {
        Face::North => [l, c, r, d],
        Face::East => [1. - d, l, 1. - c, r],
        Face::South => [l, 1. - d, r, 1. - c],
        Face::West => [c, l, d, r],
    }
}

/// Visual cascade derived from a steep, wet-to-wet head drop. These
/// quads do not simulate runoff; the source and foot never paint dry land.
fn runoff_marks(
    out: &mut Vec<LumenQuadInstance>,
    pane: [u16; 2],
    [source, foot]: [[f32; 2]; 2],
    pitch: f32,
    face: Face,
    phase: f32,
) {
    let strength = (std::f32::consts::PI * phase).sin();
    push(
        out,
        pane,
        source,
        pitch,
        coast_rect(face, 0.17, 0.83, 0.0, 0.23),
        RUNOFF_BODY,
        0.25,
    );
    let fall = 0.015 + 0.19 * (1.0 - phase);
    push(
        out,
        pane,
        source,
        pitch,
        coast_rect(face, 0.27, 0.73, fall, fall + 0.045),
        RUNOFF_FOAM,
        0.12 + 0.30 * strength,
    );
    let toe = 0.04 + 0.17 * phase;
    let spread = 0.14 + 0.12 * phase;
    push(
        out,
        pane,
        foot,
        pitch,
        coast_rect(
            face.opposite(),
            0.5 - spread,
            0.5 + spread,
            toe,
            toe + 0.055,
        ),
        RUNOFF_FOAM,
        0.10 + 0.28 * strength,
    );
}

/// Adjacent wet cells sample precisely the same crest at their shared grid
/// edge. A long traveling wave keeps neighboring facets overlapping in depth
/// without moving the white line in lockstep along an entire coast.
fn stitched_crest(
    out: &mut Vec<LumenQuadInstance>,
    pane: [u16; 2],
    [tile, far]: [[f32; 2]; 2],
    face: Face,
    [low, high]: [bool; 2],
    tangent: i32,
    phase: f32,
) {
    let sample = |s: f32| {
        let swirl = (std::f32::consts::TAU * (phase - s / 17.0).fract()).cos();
        let swell = 0.5 + 0.5 * swirl;
        (
            0.05 + 0.12 * swell,
            0.045 + 0.018 * swell,
            0.14 + 0.23 * swell,
        )
    };
    let t = tangent as f32;
    let tint = [0.64, 0.88, 0.91];
    let project = |axis: usize, v: f32| match v {
        0.0 => tile[axis],
        1.0 => far[axis],
        _ => tile[axis] + (far[axis] - tile[axis]) * v,
    };
    for (l, r, position, lift, opacity) in [
        (if low { 0.0 } else { 0.17 }, 0.35, 0.0, 0.0, 0.8),
        (0.30, 0.70, 0.5, 0.012, 1.0),
        (0.65, if high { 1.0 } else { 0.83 }, 1.0, 0.0, 0.8),
    ] {
        let (retreat, thick, alpha) = sample(t + position);
        let [x0, y0, x1, y1] = coast_rect(face, l, r, retreat + lift, retreat + lift + thick);
        push_screen(
            out,
            pane,
            [
                project(0, x0),
                project(1, y0),
                project(0, x1),
                project(1, y1),
            ],
            tint,
            alpha * opacity,
        );
    }
}

/// Three small, blended facets of one moving crest, not additional foam on
/// top of the ordinary edge. A moving retreat exposes the translucent blue
/// tile underneath, and soft tapered shoulders break the ruler-straight bar.
#[allow(clippy::too_many_arguments)]
fn shallow_arc(
    out: &mut Vec<LumenQuadInstance>,
    pane: [u16; 2],
    tile: [f32; 2],
    pitch: f32,
    face: Face,
    depth: u32,
    cycle: f32,
    key: u64,
) {
    let wetness =
        ((depth - WET_CONTACT) as f32 / (SHALLOW_MAX_MU - WET_CONTACT) as f32).clamp(0., 1.);
    let swell = (std::f32::consts::PI * cycle).sin();
    let retreat = 0.025 + 0.136 * cycle;
    let apex = 0.43 + 0.14 * unit(key >> 16);
    let width = 0.39 + 0.13 * swell + 0.10 * wetness;
    let centered = width * 0.38;
    let half = width * 0.5;
    let tuft = 0.018 + 0.031 * swell;
    let solid = 0.028 + 0.018 * swell;
    let thickness = solid.max(0.58 / pitch);
    let soft = [0.55, 0.83, 0.83];
    let mist = [0.68, 0.91, 0.91];
    let rgb = if wetness > 0.60 { EDGE_BLUE } else { mist };
    let opacity = (0.08 + 0.35 * swell) * (0.68 + 0.32 * wetness);
    for (a, b, offset, k, color) in [
        (apex - half, apex - centered * 0.38, tuft, 0.52, soft),
        (
            apex - centered * 0.55,
            apex + centered * 0.55,
            0.0,
            1.0,
            rgb,
        ),
        (apex + centered * 0.38, apex + half, tuft * 0.79, 0.58, soft),
    ] {
        let r = coast_rect(
            face,
            a,
            b,
            retreat + offset,
            retreat + offset + thickness * k,
        );
        push(out, pane, tile, pitch, r, color, opacity * k);
    }
}

fn push(
    out: &mut Vec<LumenQuadInstance>,
    pane: [u16; 2],
    tile: [f32; 2],
    pitch: f32,
    [l, t, r, b]: [f32; 4],
    tint: [f32; 3],
    alpha: f32,
) {
    push_screen(
        out,
        pane,
        [
            tile[0] + pitch * l.clamp(0.0, 1.0),
            tile[1] + pitch * t.clamp(0.0, 1.0),
            tile[0] + pitch * r.clamp(0.0, 1.0),
            tile[1] + pitch * b.clamp(0.0, 1.0),
        ],
        tint,
        alpha,
    );
}

fn push_screen(
    out: &mut Vec<LumenQuadInstance>,
    pane: [u16; 2],
    [x0, y0, x1, y1]: [f32; 4],
    [red, green, blue]: [f32; 3],
    alpha: f32,
) {
    let (x0, y0) = (x0.max(0.0), y0.max(0.0));
    let (x1, y1) = (x1.min(f32::from(pane[0])), y1.min(f32::from(pane[1])));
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
    fn near_shallow_crest_is_tapered_and_requires_solid_dry_contact() {
        use eidolith::entropy::EntropyMaterial;
        let pane = [512, 512];
        let camera = Camera::fit(32, pane);
        let get = |x: u16, y: u16| {
            let wet = x == 16 && y == 16;
            Some(EntropyCell {
                water_mu: if wet { 90 } else { 0 },
                material: EntropyMaterial::Sand,
                ..EntropyCell::default()
            })
        };
        let render = |phase, get: fn(u16, u16) -> Option<EntropyCell>| {
            let mut q = Vec::new();
            append_waves(32, camera, pane, phase, get, &mut q);
            q
        };
        let a = render(0.7, get);
        let b = render(1.5, get);
        assert_eq!(a.len(), 3);
        assert_eq!(b.len(), 3);
        assert_ne!(a, b);
        let cell = 256.0..=272.0;
        assert!(a
            .iter()
            .chain(&b)
            .all(|q| [q.x0, q.x1, q.y0, q.y1].iter().all(|x| cell.contains(x)) && q.flags == 0));
        assert!(a[1].ta > a[0].ta && a[1].y0 < a[0].y0);
        let film = render(0.7, |x, y| {
            Some(EntropyCell {
                water_mu: if x == 16 && y == 16 { 90 } else { 12 },
                ..EntropyCell::default()
            })
        });
        assert_eq!(film.len(), 1, "film remains on the original simple path");
        let ice = render(0.7, |x, y| {
            Some(EntropyCell {
                water_mu: if x == 16 && y == 16 { 90 } else { 0 },
                ice_mu: 1,
                ..Default::default()
            })
        });
        assert!(ice.is_empty());
        let mut capped = vec![a[0]; MAX_FRAME_QUADS - 2];
        assert_eq!(append_waves(32, camera, pane, 0.7, get, &mut capped), 1);
        assert_eq!(capped.len(), MAX_FRAME_QUADS - 1);
    }

    #[test]
    fn true_neighbor_banks_share_foam_and_frozen_gap_breaks_only_its_run() {
        use eidolith::entropy::EntropyMaterial;
        let cam = Camera::fit(32, PANE);
        let o = cam.origin(PANE);
        let pitch = cam.pitch();
        let seam = o[0] + 16.0 * pitch;
        // Width 3 shallow inlet with genuine solid dry north banks.
        let fixture = |x, y, ice| {
            Some(EntropyCell {
                water_mu: if y == 12 && (15..=17).contains(&x) {
                    82
                } else {
                    0
                },
                ice_mu: u32::from(ice && x == 16 && y == 12),
                material: EntropyMaterial::Sand,
                ..EntropyCell::default()
            })
        };
        let live = collect(cam, 0.4, |x, y| fixture(x, y, false));
        let moved = collect(cam, 0.8, |x, y| fixture(x, y, false));
        let gap = collect(cam, 0.4, |x, y| fixture(x, y, true));
        assert_eq!(live.len(), 9);
        assert_eq!(moved.len(), 9);
        assert_eq!(gap.len(), 6);
        assert_ne!(moved, live);
        let matches = |q: &[LumenQuadInstance]| {
            q.iter().any(|a| {
                a.x1 == seam
                    && q.iter().any(|b| {
                        b.x0 == seam && a.y0 == b.y0 && a.y1 == b.y1 && a.ta == b.ta && a.tr == b.tr
                    })
            })
        };
        assert!(matches(&live) && matches(&moved));
        assert!(!matches(&gap));
        // Ablate just the stitch by restoring the original independent
        // near-water geometry on the same known bank cells, phase and pane.
        let mut independent = Vec::new();
        for x in 15..=17 {
            let key = hash_domain(0x4142_5857, 0x5741_5645, 0, x, 12, 0);
            let cycle = (0.4 * 0.31 + unit(key) * 7.0).fract();
            shallow_arc(
                &mut independent,
                PANE,
                [o[0] + x as f32 * pitch, o[1] + 12.0 * pitch],
                pitch,
                Face::North,
                82,
                cycle,
                key,
            );
        }
        assert_eq!(independent.len(), live.len());
        assert!(!matches(&independent));
        let north = o[1] + 12.0 * pitch;
        assert!(live
            .iter()
            .chain(&gap)
            .all(|q| q.flags == 0 && q.y0 >= north && q.y1 <= north + pitch));
    }

    #[test]
    fn wet_steps_draw_a_bounded_moving_cascade_only_with_real_downhill_head() {
        use eidolith::entropy::EntropyMaterial;
        let mut cam = Camera::fit(32, PANE);
        cam.zoom_at(32, PANE, [265.5, 178.2], 1.55);
        let render = |phase, lower_height, lower_water, frozen| {
            collect(cam, phase, |x, y| {
                Some(EntropyCell {
                    material: EntropyMaterial::Sand,
                    water_mu: match (x, y) {
                        (15, 12) => 260,
                        (16, 12) => lower_water,
                        _ => 0,
                    },
                    elevation_cm: if x == 15 { 78 } else { lower_height },
                    ice_mu: u32::from(frozen && (x, y) == (16, 12)),
                    ..EntropyCell::default()
                })
            })
            .into_iter()
            .filter(|q| [RUNOFF_BODY[0], RUNOFF_FOAM[0]].contains(&q.tr))
            .collect::<Vec<_>>()
        };
        let a = render(0.15, 18, 300, false);
        let b = render(0.55, 18, 300, false);
        assert_eq!(a.len(), 3);
        assert_eq!(b.len(), 3);
        assert_ne!(a, b);
        let o = cam.origin(PANE);
        let p = cam.pitch();
        let seam = o[0] + 16.0 * p;
        assert!((a[0].x1 - seam).abs() < 0.001);
        assert!(a[1].x1 <= seam + 0.001 && a[2].x0 >= seam - 0.001);
        assert!(a
            .iter()
            .chain(&b)
            .all(|q| q.flags == 0 && q.y0 >= o[1] + 12.0 * p && q.y1 <= o[1] + 13.0 * p + 0.001));
        assert!(render(0.15, 18, 0, false).is_empty());
        assert!(render(0.15, 18, 300, true).is_empty());
        assert!(render(0.15, 72, 300, false).is_empty());
        assert!(render(0.15, 18, 2_000, false).is_empty());
    }

    #[test]
    fn mixed_depth_breaker_shares_exact_edge_but_never_crosses_a_frozen_pocket() {
        use eidolith::entropy::EntropyMaterial;
        let mut cam = Camera::fit(32, PANE);
        cam.zoom_at(32, PANE, [249.7, 201.3], 1.13);
        cam.pan(32, PANE, [11.73, -13.41]);
        let origin = cam.origin(PANE);
        let pitch = cam.pitch();
        let seam = origin[0] + 16.0 * pitch;
        let north = origin[1] + 12.0 * pitch;
        let render = |phase, freeze| {
            collect(cam, phase, |x, y| {
                let depth = match (x, y) {
                    (15, 12) => 82,
                    (16, 12) => 760,
                    _ => 0,
                };
                Some(EntropyCell {
                    material: EntropyMaterial::Sand,
                    water_mu: depth,
                    ice_mu: u32::from(freeze && x == 16 && y == 12),
                    ..EntropyCell::default()
                })
            })
        };
        let shared = |quads: &[LumenQuadInstance]| {
            let left = quads.iter().find(|q| q.x1 == seam)?;
            let right = quads.iter().find(|q| q.x0 == seam)?;
            (left.y0 == right.y0 && left.y1 == right.y1 && left.ta == right.ta).then_some(*left)
        };
        let live = render(0.4, false);
        let moved = render(0.8, false);
        assert_eq!(live.len(), 6);
        assert_eq!(moved.len(), 6);
        let a = shared(&live).expect("shallow/deep join");
        let b = shared(&moved).expect("moving shallow/deep join");
        assert_ne!(a.y0, b.y0);
        assert!(live.iter().chain(&moved).all(|q| q.flags == 0
            && q.y0 >= north
            && q.y1 <= north + pitch
            && q.x0 >= seam - pitch
            && q.x1 <= seam + pitch));
        let iced = render(0.4, true);
        assert_eq!(iced.len(), 3);
        assert!(iced.iter().all(|q| q.x1 <= seam));
        assert!(shared(&iced).is_none());
    }

    #[test]
    fn stitched_crest_travels_along_bank_and_keeps_fractional_pan_joins_exact() {
        use eidolith::entropy::EntropyMaterial;
        let mut cam = Camera::fit(32, PANE);
        cam.zoom_at(32, PANE, [259.7, 201.7], 1.13);
        // Use a vertical coast to exercise transposed join geometry; a lava
        // tile is a hole, not an alternate wet crest or an eligible bank.
        let render = |cam, phase, cut| {
            collect(cam, phase, |x, y| {
                let wet = x == 16 && (10..=17).contains(&y);
                Some(EntropyCell {
                    water_mu: if wet { 72 } else { 0 },
                    lava_mu: u32::from(cut && x == 16 && y == 13),
                    material: EntropyMaterial::Sand,
                    ..EntropyCell::default()
                })
            })
        };
        let origin = cam.origin(PANE);
        let pitch = cam.pitch();
        let joins = |cam: Camera, quads: &[LumenQuadInstance], y: i32| {
            let screen = cam.origin(PANE)[1] + y as f32 * cam.pitch();
            let a = quads.iter().find(|q| q.y1 == screen)?;
            let b = quads.iter().find(|q| q.y0 == screen)?;
            (a.x0 == b.x0 && a.x1 == b.x1 && a.ta == b.ta).then_some(*a)
        };
        let original = render(cam, 0.75, false);
        assert_eq!(original.len(), 24);
        let a = joins(cam, &original, 12).unwrap();
        let b = joins(cam, &original, 13).unwrap();
        assert_ne!(
            a.x0, b.x0,
            "crest depth varies along the same straight bank"
        );
        let travel = render(cam, 0.75 + (1.0 / 17.0) / 0.31, false);
        let next = joins(cam, &travel, 13).unwrap();
        assert!((a.x0 - next.x0).abs() < 0.001);
        assert!((a.ta - next.ta).abs() < 0.001);
        cam.pan(32, PANE, [11.73, -13.41]);
        let shifted = render(cam, 0.75, false);
        let c = joins(cam, &shifted, 12).unwrap();
        assert!((a.x0 - origin[0] - (c.x0 - cam.origin(PANE)[0])).abs() < 0.001);
        assert_eq!(a.ta, c.ta);
        let cut = render(cam, 0.75, true);
        assert_eq!(cut.len(), 21);
        assert!(joins(cam, &cut, 12).is_some());
        assert!(joins(cam, &cut, 13).is_none() && joins(cam, &cut, 14).is_none());
        let y0 = cam.origin(PANE)[1] + 13.0 * pitch;
        let y1 = cam.origin(PANE)[1] + 14.0 * pitch;
        assert!(cut.iter().all(|q| q.y1 <= y0 || q.y0 >= y1));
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
