// SPDX-License-Identifier: Apache-2.0
//! Native close-view bank shading from live ENTROPY heights and media.
//! The existing water pass still owns foam. These are muted shadows, not
//! new land, painted water, colliders, or elevated geometry.
use crate::view::{Camera, MAX_FRAME_QUADS};
use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    lumen_aion::LumenQuadInstance,
};

const MAX_QUADS: usize = 96;
const MIN_PITCH: f32 = 12.;
const LEGACY_SIDE: u16 = 128;
const MAX_SAMPLES: usize = 128 * 128;
const FALL_CM: i32 = 10;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ShoreStats {
    pub wet_banks: usize,
    pub dry_ledges: usize,
    pub quads: usize,
    pub truncated: bool,
}

fn safe(c: EntropyCell) -> bool {
    !c.burning && c.lava_mu == 0 && c.ice_mu == 0
}
fn rock(m: EntropyMaterial) -> bool {
    matches!(
        m,
        EntropyMaterial::Stone
            | EntropyMaterial::FirebreakStone
            | EntropyMaterial::Bedrock
            | EntropyMaterial::Rubble
    )
}

#[derive(Clone, Copy)]
enum Edge {
    Bank,
    Ledge,
}
fn grade(a: EntropyCell, b: EntropyCell, south_east_facing: bool) -> Option<(Edge, f32)> {
    if !safe(a) || !safe(b) || a.water_mu != 0 || !a.material.is_solid() {
        return None;
    }
    let drop = a.elevation_cm.saturating_sub(b.elevation_cm);
    if b.water_mu > 0 {
        // Thin puddles can be wet, but do not get a visually carved bank.
        return (b.water_mu >= 20 && drop >= 2).then_some((
            Edge::Bank,
            ((drop as f32 * 0.08) + (b.water_mu.min(100) as f32 * 0.004)).clamp(0.15, 1.),
        ));
    }
    (south_east_facing && b.material.is_solid() && drop >= FALL_CM && rock(a.material)).then_some((
        Edge::Ledge,
        ((drop - FALL_CM).min(16) as f32 / 16.).clamp(0., 1.),
    ))
}

fn shade(color: [f32; 4], bounds: [f32; 4], pane: [u16; 2]) -> Option<LumenQuadInstance> {
    let [l, t, r, b] = bounds;
    let (x0, y0, x1, y1) = (
        l.max(0.),
        t.max(0.),
        r.min(f32::from(pane[0])),
        b.min(f32::from(pane[1])),
    );
    let [tr, tg, tb, ta] = color;
    (x1 > x0 && y1 > y0).then_some(LumenQuadInstance {
        x0,
        y0,
        x1,
        y1,
        u0: 0.,
        v0: 0.,
        u1: 1.,
        v1: 1.,
        tr,
        tg,
        tb,
        ta,
        br: tr,
        bg: tg,
        bb: tb,
        ba: ta,
        flags: 0,
    })
}

/// Append after terrain, before world objects and waves. The budget is total
/// frame quads, so callers can reserve actor/UI capacity. The supplied closure
/// should sample actual cells, including the two-tile guard around view edges.
pub fn append(
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    limit: usize,
    mut get: impl FnMut(u16, u16) -> Option<EntropyCell>,
    quads: &mut Vec<LumenQuadInstance>,
) -> ShoreStats {
    let mut out = ShoreStats::default();
    let pitch = camera.pitch();
    if (!(1..=LEGACY_SIDE).contains(&side) && side != 256)
        || pane.contains(&0)
        || !(MIN_PITCH..=96.).contains(&pitch)
    {
        return out;
    }
    let origin = camera.origin(pane);
    let axis = |i: usize| {
        let s = f32::from(side);
        let l = (-origin[i] / pitch).floor().clamp(0., s) as u16;
        let r = ((f32::from(pane[i]) - origin[i]) / pitch)
            .ceil()
            .clamp(0., s) as u16;
        (l, r)
    };
    let (left, right) = axis(0);
    let (top, bottom) = axis(1);
    let lx = left.saturating_sub(2);
    let ty = top.saturating_sub(2);
    let rx = right.saturating_add(2).min(side);
    let by = bottom.saturating_add(2).min(side);
    let w = usize::from(rx.saturating_sub(lx));
    let samples = w * usize::from(by.saturating_sub(ty));
    if samples > MAX_SAMPLES {
        out.truncated = true;
        return out;
    }
    let mut cells = Vec::with_capacity(samples);
    for y in ty..by {
        for x in lx..rx {
            cells.push(get(x, y));
        }
    }
    let at = |x: u16, y: u16| {
        if (lx..rx).contains(&x) && (ty..by).contains(&y) {
            cells[usize::from(y - ty) * w + usize::from(x - lx)]
        } else {
            None
        }
    };
    let budget = MAX_QUADS.min(MAX_FRAME_QUADS.min(limit).saturating_sub(quads.len()));
    let fade = ((pitch - 10.) / 13.).clamp(0.17, 1.);
    // Render stable absolute coordinates with a halo; an edge's cap comes
    // from its actual neighboring geometry, not viewport boundaries.
    for y in top.saturating_sub(1)..bottom.saturating_add(1).min(side) {
        for x in left.saturating_sub(1)..right.saturating_add(1).min(side) {
            let Some(a) = at(x, y) else {
                continue;
            };
            for (dx, dy) in [(1i16, 0i16), (0, 1), (-1, 0), (0, -1)] {
                let eligible = |x: u16, y: u16| {
                    let (nx, ny) = (x.checked_add_signed(dx)?, y.checked_add_signed(dy)?);
                    grade(at(x, y)?, at(nx, ny)?, dx > 0 || dy > 0)
                };
                let Some((kind, power)) = eligible(x, y) else {
                    continue;
                };
                let pos = [
                    origin[0] + f32::from(x) * pitch,
                    origin[1] + f32::from(y) * pitch,
                ];
                let (tangent, perp, sign) = if dx != 0 { (1, 0, dx) } else { (0, 1, dy) };
                let border = pos[perp] + if sign > 0 { pitch } else { 0. };
                let u = pos[tangent];
                let neighbor = |offset: i16| {
                    let x = x.checked_add_signed(if tangent == 0 { offset } else { 0 })?;
                    let y = y.checked_add_signed(if tangent == 1 { offset } else { 0 })?;
                    eligible(x, y).map(|(k, _)| {
                        matches!(
                            (k, kind),
                            (Edge::Bank, Edge::Bank) | (Edge::Ledge, Edge::Ledge)
                        )
                    })
                };
                let cap0 = neighbor(-1) != Some(true);
                let cap1 = neighbor(1) != Some(true);
                let ground = a.material;
                let mut batch = [None; 3];
                for ring in 0..3 {
                    // Three narrow bands with increasingly shortened ends
                    // approximate a soft capsule. Water-side opacity only
                    // uses muted dark shades, never another shoreline/foam.
                    let (d0, d1, base, opacity) = match kind {
                        Edge::Bank => {
                            let bands = [
                                (-0.075, 0.0, 0.24),
                                (0.0, 0.065, 0.36),
                                (0.065, 0.145, 0.16),
                            ];
                            let (a, b, c) = bands[ring];
                            let rgb = if ring == 0 {
                                match ground {
                                    EntropyMaterial::Sand => [0.29, 0.24, 0.15],
                                    EntropyMaterial::Stone | EntropyMaterial::Bedrock => {
                                        [0.21, 0.23, 0.23]
                                    }
                                    _ => [0.16, 0.21, 0.14],
                                }
                            } else {
                                [0.075, 0.19, 0.19]
                            };
                            (a, b, rgb, c)
                        }
                        Edge::Ledge => {
                            let (a, b, c) =
                                [(-0.19, -0.13, 0.16), (-0.13, 0., 0.36), (0., 0.072, 0.18)][ring];
                            (
                                a,
                                b,
                                if ring == 0 {
                                    [0.59, 0.53, 0.43]
                                } else {
                                    [0.15, 0.15, 0.18]
                                },
                                c,
                            )
                        }
                    };
                    let rounded = [0.18, 0.035, 0.095][ring] * pitch;
                    let (start, end) = (
                        u + if cap0 { rounded } else { 0. },
                        u + pitch - if cap1 { rounded } else { 0. },
                    );
                    let scale = 0.75 + 0.30 * power;
                    let (p0, p1) = (
                        border + d0 * pitch * f32::from(sign) * scale,
                        border + d1 * pitch * f32::from(sign) * scale,
                    );
                    let (lo, hi) = (p0.min(p1), p0.max(p1));
                    let rect = if tangent == 0 {
                        [start, lo, end, hi]
                    } else {
                        [lo, start, hi, end]
                    };
                    let [r, g, b] = base;
                    batch[ring] = shade(
                        [r, g, b, opacity * fade * (0.72 + 0.28 * power)],
                        rect,
                        pane,
                    );
                }
                let n = batch.iter().flatten().count();
                if n == 0 {
                    continue;
                }
                if out.quads + n > budget {
                    out.truncated = true;
                    return out;
                }
                out.quads += n;
                match kind {
                    Edge::Bank => out.wet_banks += 1,
                    Edge::Ledge => out.dry_ledges += 1,
                }
                quads.extend(batch.into_iter().flatten());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn site(x: u16, y: u16) -> Option<EntropyCell> {
        if x >= 16 || y >= 16 {
            return None;
        }
        let mut c = EntropyCell {
            material: EntropyMaterial::Stone,
            elevation_cm: 45,
            ..Default::default()
        };
        if x == 5 && y == 4 {
            c.water_mu = 60;
            c.elevation_cm = 35;
        }
        if x == 4 && y == 5 {
            c.elevation_cm = 32;
        }
        Some(c)
    }
    #[test]
    fn bank_and_ledge_require_actual_live_media_and_slope() {
        let camera = Camera::fit(16, [320, 320]);
        let mut q = vec![];
        let s = append(16, camera, [320, 320], 200, site, &mut q);
        assert!(s.wet_banks > 0 && s.dry_ledges > 0);
        assert_eq!(s.quads, q.len());
        assert!(q
            .iter()
            .all(|q| q.flags == 0 && (q.x1 - q.x0).min(q.y1 - q.y0) < 6.));
        let bank = site(4, 4).unwrap();
        let wet = site(5, 4).unwrap();
        assert!(matches!(grade(bank, wet, true), Some((Edge::Bank, _))));
        for blocker in [
            EntropyCell { ice_mu: 30, ..wet },
            EntropyCell {
                burning: true,
                ..wet
            },
            EntropyCell { lava_mu: 50, ..wet },
        ] {
            assert!(grade(bank, blocker, true).is_none());
        }
        assert!(grade(
            bank,
            EntropyCell {
                water_mu: 0,
                elevation_cm: 43,
                ..wet
            },
            true
        )
        .is_none());
        assert!(grade(bank, site(4, 5).unwrap(), false).is_none());
        assert!(
            append(
                16,
                Camera::fit(16, [96, 96]),
                [96, 96],
                200,
                site,
                &mut vec![]
            )
            .quads
                == 0
        );
    }
    #[test]
    fn stationary_world_geometry_tracks_pan_and_hard_limit() {
        let pane = [192, 192];
        let mut camera = Camera::fit(16, pane);
        camera.zoom_at(16, pane, [96., 96.], 2.);
        camera.pan(16, pane, [84., 84.]);
        let mut a = vec![];
        append(16, camera, pane, 200, site, &mut a);
        camera.pan(16, pane, [-3., -2.]);
        let mut b = vec![];
        append(16, camera, pane, 200, site, &mut b);
        assert!(!a.is_empty() && a.len() == b.len());
        for (a, b) in a.iter().zip(&b) {
            assert!((b.x0 - a.x0 + 3.).abs() < 0.002 && (b.y0 - a.y0 + 2.).abs() < 0.002);
            assert_eq!(a.ta, b.ta);
        }
        let mut q = vec![];
        let budget = append(16, camera, pane, 2, site, &mut q);
        assert!(budget.truncated && q.is_empty());
    }
    #[test]
    fn shore_256_draws_far_bank_with_no_fetch_beyond_the_legacy_sample_budget() {
        let pane = [192, 192];
        let mut camera = Camera::fit(256, pane);
        camera.zoom_at(256, pane, [96., 96.], 32.);
        camera.pan(256, pane, [-6000., -6000.]);
        let mut out = Vec::new();
        let stats = append(
            256,
            camera,
            pane,
            200,
            |x, y| {
                assert!(x < 256 && y < 256);
                if (x, y) == (254, 255) {
                    Some(EntropyCell {
                        material: EntropyMaterial::Stone,
                        elevation_cm: 45,
                        ..Default::default()
                    })
                } else if (x, y) == (255, 255) {
                    Some(EntropyCell {
                        material: EntropyMaterial::Soil,
                        water_mu: 60,
                        elevation_cm: 35,
                        ..Default::default()
                    })
                } else {
                    None
                }
            },
            &mut out,
        );
        assert_eq!(stats.wet_banks, 1);
        assert!(out.iter().all(|q| q.x1 <= 192. && q.y1 <= 192.));
        let large = [2048, 2048];
        let mut camera = Camera::fit(256, large);
        camera.zoom_at(256, large, [1024., 1024.], 1.5);
        let stats = append(
            256,
            camera,
            large,
            200,
            |_, _| panic!("over-budget sample"),
            &mut Vec::new(),
        );
        assert!(stats.truncated && stats.quads == 0);
    }
}
