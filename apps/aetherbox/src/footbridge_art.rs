// SPDX-License-Identifier: Apache-2.0
//! Pixel-scale timber on explicitly approved native crossings. Nothing here
//! changes hydraulic state, pathing, construction, or resource ownership.
use crate::view::{Camera, MAX_FRAME_QUADS};
use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    lumen_aion::LumenQuadInstance,
};
use std::collections::BTreeMap;

pub type Tile = (u16, u16);
pub const MAX_QUADS: usize = 72;
const MAX_CROSSINGS: usize = 16;
const MIN_PITCH: f32 = 4.0;
const DETAIL_PITCH: f32 = 11.0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BridgeVisual {
    /// The actual native approved water tile, not either of its approaches.
    pub tile: Tile,
    pub east_west: bool,
    /// May be set only from the bridge owner's actual degraded status.
    pub degraded: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BridgeArtStats {
    pub intact: usize,
    pub degraded: usize,
    pub quads: usize,
}

fn safe(c: EntropyCell) -> bool {
    !c.burning && c.lava_mu == 0 && c.ice_mu == 0 && c.material.is_solid()
}
fn bank(c: EntropyCell) -> bool {
    safe(c) && c.water_mu <= 32
}

fn banks(b: BridgeVisual, side: u16) -> Option<[Tile; 2]> {
    let (x, y) = b.tile;
    if x >= side || y >= side {
        return None;
    }
    if b.east_west {
        Some([
            (x.checked_sub(1)?, y),
            (x.checked_add(1).filter(|&v| v < side)?, y),
        ])
    } else {
        Some([
            (x, y.checked_sub(1)?),
            (x, y.checked_add(1).filter(|&v| v < side)?),
        ])
    }
}

#[derive(Clone, Copy)]
struct Slat {
    rect: [f32; 4],
    rgb: [f32; 3],
    alpha: f32,
}
const fn finish(rect: [f32; 4], rgb: [f32; 3], alpha: f32) -> Slat {
    Slat { rect, rgb, alpha }
}

fn native_quad(
    s: Slat,
    b: BridgeVisual,
    anchor: [f32; 2],
    pitch: f32,
    pane: [u16; 2],
) -> Option<LumenQuadInstance> {
    let [near, l, far, r] = s.rect;
    let [x0, y0, x1, y1] = if b.east_west {
        [near, l, far, r]
    } else {
        [l, near, r, far]
    };
    let bounds = [
        anchor[0] + x0 * pitch,
        anchor[1] + y0 * pitch,
        anchor[0] + x1 * pitch,
        anchor[1] + y1 * pitch,
    ];
    let [x0, y0, x1, y1] = [
        bounds[0].max(0.0),
        bounds[1].max(0.0),
        bounds[2].min(f32::from(pane[0])),
        bounds[3].min(f32::from(pane[1])),
    ];
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let mix = |y: f32| 1.06 - 0.20 * ((y - bounds[1]) / (bounds[3] - bounds[1])).clamp(0.0, 1.0);
    let [tr, tg, tb] = s.rgb.map(|v| v * mix(y0));
    let [br, bg, bb] = s.rgb.map(|v| v * mix(y1));
    Some(LumenQuadInstance {
        x0,
        y0,
        x1,
        y1,
        u0: 0.0,
        v0: 0.0,
        u1: 0.0,
        v1: 0.0,
        tr,
        tg,
        tb,
        ta: s.alpha,
        br,
        bg,
        bb,
        ba: s.alpha,
        flags: 0,
    })
}

fn paint(
    b: BridgeVisual,
    anchor: [f32; 2],
    pitch: f32,
    pane: [u16; 2],
    bank_rock: bool,
) -> [Option<LumenQuadInstance>; 18] {
    let mut out = [None; 18];
    let mut n = 0;
    let mut add = |s| {
        out[n] = native_quad(s, b, anchor, pitch, pane);
        n += 1;
    };
    let ground = if bank_rock {
        [0.37, 0.34, 0.27]
    } else {
        [0.31, 0.24, 0.137]
    };
    // Anchored inset feet on each approved bank, followed by the continuous
    // shadowed underside above the channel and actual warm timber decking.
    add(finish([-0.76, -0.29, -0.52, 0.29], ground, 0.83));
    add(finish([0.52, -0.29, 0.76, 0.29], ground, 0.83));
    add(finish(
        [-0.692, -0.247, 0.692, 0.307],
        [0.24, 0.151, 0.095],
        0.94,
    ));
    let deck = if b.degraded {
        [0.455, 0.339, 0.245]
    } else {
        [0.578, 0.381, 0.20]
    };
    add(finish([-0.672, -0.238, 0.671, 0.245], deck, 1.0));
    if pitch >= DETAIL_PITCH {
        // Five slightly different slats retain the impression of handmade
        // wood at close zoom; interleaved narrow dark gaps expose the deck.
        for i in 0..5 {
            let x = -0.61 + 0.246 * (i as f32);
            let tint = if (i + usize::from(b.east_west)) % 2 == 0 {
                0.10
            } else {
                0.025
            };
            add(finish(
                [x, -0.218, x + 0.212, 0.216],
                deck.map(|v| v + tint),
                0.97,
            ));
        }
    }
    let rail = [0.29, 0.190, 0.122];
    let brass = [0.72, 0.481, 0.236];
    add(finish([-0.661, -0.292, 0.662, -0.211], rail, 1.0));
    if b.degraded {
        // Exposed split, not simulated structural damage or altered legality.
        add(finish([-0.660, 0.205, -0.16, 0.281], rail, 1.0));
        add(finish([0.23, 0.205, 0.662, 0.281], rail, 1.0));
        if pitch >= DETAIL_PITCH {
            add(finish(
                [-0.074, -0.16, -0.024, 0.172],
                [0.233, 0.163, 0.125],
                0.88,
            ));
        }
    } else {
        add(finish([-0.660, 0.201, 0.662, 0.278], rail, 1.0));
        if pitch >= DETAIL_PITCH {
            add(finish([-0.612, -0.283, 0.615, -0.254], brass, 0.77));
            add(finish([-0.612, 0.210, 0.615, 0.238], brass, 0.66));
        }
    }
    if pitch >= DETAIL_PITCH {
        for end in [-0.59, 0.52] {
            add(finish([end, -0.320, end + 0.074, -0.216], brass, 1.0));
            add(finish([end, 0.205, end + 0.074, 0.319], brass, 1.0));
        }
    }
    out
}

/// Append once from the build owner's approved active view. Ground sampling
/// is a stale-art guard, not construction qualification; the owner's exact
/// navigable water-depth, load, and expiry contracts still apply.
pub fn append(
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    bridges: impl IntoIterator<Item = BridgeVisual>,
    mut sample: impl FnMut(u16, u16) -> Option<EntropyCell>,
    out: &mut Vec<LumenQuadInstance>,
) -> BridgeArtStats {
    let mut stats = BridgeArtStats::default();
    let limit = MAX_FRAME_QUADS.saturating_sub(out.len()).min(MAX_QUADS);
    let pitch = camera.pitch();
    if limit == 0 || pane.contains(&0) || pitch < MIN_PITCH {
        return stats;
    }
    let origin = camera.origin(pane);
    let mut approved = BTreeMap::new();
    for b in bridges.into_iter().take(MAX_CROSSINGS) {
        approved.entry(b.tile).or_insert(b);
    }
    for b in approved.into_values() {
        let Some([(ax, ay), (bx, by)]) = banks(b, side) else {
            continue;
        };
        let (x, y) = b.tile;
        let anchor = [
            origin[0] + (f32::from(x) + 0.5) * pitch,
            origin[1] + (f32::from(y) + 0.5) * pitch,
        ];
        if !(0..2).all(|i| anchor[i] + pitch > 0.0 && anchor[i] - pitch < f32::from(pane[i])) {
            continue;
        }
        let (Some(before), Some(mid), Some(after)) = (sample(ax, ay), sample(x, y), sample(bx, by))
        else {
            continue;
        };
        if !bank(before) || !bank(after) || !safe(mid) || !(33..=159).contains(&mid.water_mu) {
            continue;
        }
        let rocky = |c: EntropyCell| {
            matches!(
                c.material,
                EntropyMaterial::Stone
                    | EntropyMaterial::Rubble
                    | EntropyMaterial::FirebreakStone
                    | EntropyMaterial::Bedrock
            )
        };
        let parts = paint(b, anchor, pitch, pane, rocky(before) || rocky(after));
        let n = parts.iter().flatten().count();
        if n == 0 {
            continue;
        }
        if n > limit.saturating_sub(stats.quads) {
            break;
        }
        stats.quads += n;
        if b.degraded {
            stats.degraded += 1;
        } else {
            stats.intact += 1;
        }
        out.extend(parts.into_iter().flatten());
    }
    stats
}

#[cfg(test)]
mod tests {
    use super::*;
    fn approved(east_west: bool) -> BridgeVisual {
        BridgeVisual {
            tile: (4, 4),
            east_west,
            degraded: false,
        }
    }
    fn dry() -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            ..Default::default()
        }
    }
    fn wet() -> EntropyCell {
        EntropyCell {
            water_mu: 120,
            material: EntropyMaterial::Sand,
            ..dry()
        }
    }
    fn sample(x: u16, y: u16) -> Option<EntropyCell> {
        Some(if (x, y) == (4, 4) { wet() } else { dry() })
    }

    #[test]
    fn actual_dry_approaches_support_the_crossing_on_both_axes() {
        let pane = [384, 384];
        let c = Camera::fit(16, pane);
        for east in [true, false] {
            let mut q = Vec::new();
            let stat = append(16, c, pane, [approved(east)], sample, &mut q);
            assert_eq!(
                stat,
                BridgeArtStats {
                    intact: 1,
                    degraded: 0,
                    quads: 17
                }
            );
            let axis = |v: &LumenQuadInstance| if east { [v.x0, v.x1] } else { [v.y0, v.y1] };
            assert!(axis(&q[0])[1] < 96.0 && axis(&q[1])[0] > 120.0);
            let deck = axis(&q[3]);
            assert!(deck[0] < 96.0 && deck[1] > 120.0);
            assert!(q.iter().all(|v| v.flags == 0));
        }
    }
    #[test]
    fn unsafe_banks_no_approval_or_ice_are_absent_and_degradation_is_explicit() {
        let pane = [384, 384];
        let c = Camera::fit(16, pane);
        let mut q = Vec::new();
        assert_eq!(append(16, c, pane, [], sample, &mut q).quads, 0);
        let guard = |x, y| {
            Some(if (x, y) == (3, 4) || (x, y) == (4, 4) {
                wet()
            } else {
                dry()
            })
        };
        assert_eq!(
            append(16, c, pane, [approved(true)], guard, &mut q).quads,
            0
        );
        let ice = |x, y| {
            Some(if (x, y) == (4, 4) {
                EntropyCell { ice_mu: 1, ..wet() }
            } else {
                dry()
            })
        };
        assert_eq!(append(16, c, pane, [approved(true)], ice, &mut q).quads, 0);
        let f = approved(true);
        let mut worn = Vec::new();
        append(16, c, pane, [f], sample, &mut q);
        let s = append(
            16,
            c,
            pane,
            [BridgeVisual {
                degraded: true,
                ..f
            }],
            sample,
            &mut worn,
        );
        assert_eq!(s.degraded, 1);
        assert_ne!(q, worn);
        let mut full = vec![q[0]; MAX_FRAME_QUADS - 4];
        assert_eq!(append(16, c, pane, [f], sample, &mut full).quads, 0);
    }
}
