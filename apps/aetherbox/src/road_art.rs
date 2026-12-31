// SPDX-License-Identifier: Apache-2.0
//! Worn dirt edges for actual repeated traversals recorded by the transport
//! owner. This only draws; it neither routes carts nor alters terrain.
use crate::view::{Camera, MAX_FRAME_QUADS};
use eidolith::{
    entropy::{EntropyCell, EntropyMaterial},
    lumen_aion::LumenQuadInstance,
};
use std::collections::BTreeMap;

pub type Tile = (u16, u16);
pub type ObservedEdge = (Tile, Tile, u16);
pub const MIN_TRAFFIC: u16 = 2;
pub const MAX_QUADS: usize = 96;
const MAX_SCAN: usize = 256;
const MIN_PITCH: f32 = 3.0;
const MAX_USE_GRADE_CM: u32 = 145;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct RoadStats {
    pub edges: usize,
    pub junctions: usize,
    pub quads: usize,
}

#[derive(Clone, Copy)]
struct Surface {
    color: [f32; 3],
    passes: u16,
}

impl Surface {
    fn new(cell: EntropyCell, passes: u16) -> Self {
        use EntropyMaterial::*;
        let color = match cell.material {
            Sand => [0.55, 0.435, 0.284],
            Stone | Bedrock | FirebreakStone | Rubble => [0.385, 0.340, 0.265],
            _ => [0.426, 0.337, 0.214],
        };
        Self { color, passes }
    }

    fn midpoint(self, other: Self) -> Self {
        let color = std::array::from_fn(|i| (self.color[i] + other.color[i]) * 0.5);
        Self {
            color,
            passes: self.passes.min(other.passes),
        }
    }

    fn pigment(self, verge: bool) -> ([f32; 3], f32) {
        let wear = f32::from(self.passes.min(12).saturating_sub(MIN_TRAFFIC)) / 10.0;
        if verge {
            (
                [
                    self.color[0] * 0.45,
                    self.color[1] * 0.50,
                    self.color[2] * 0.55,
                ],
                0.19 + 0.11 * wear,
            )
        } else {
            (self.color, 0.47 + 0.20 * wear)
        }
    }
}

fn stable_ground(c: EntropyCell) -> bool {
    c.material.is_solid() && c.water_mu==0 && c.ice_mu==0 && c.lava_mu==0 && !c.burning
        // The coolest culture rejects hotter ground. A visible old route does
        // not imply a viable crossing for an unknown owner after conditions change.
        && c.temp_d10<=360
}

fn bounds_for(a: [f32; 2], b: [f32; 2], radius: f32) -> [f32; 4] {
    if a == b {
        return [a[0] - radius, a[1] - radius, a[0] + radius, a[1] + radius];
    }
    if a[0] == b[0] {
        [
            a[0] - radius,
            a[1].min(b[1]) + radius,
            a[0] + radius,
            a[1].max(b[1]) - radius,
        ]
    } else {
        [
            a[0].min(b[0]) + radius,
            a[1] - radius,
            a[0].max(b[0]) - radius,
            a[1] + radius,
        ]
    }
}

fn quad(bounds: [f32; 4], soil: Surface, verge: bool, pane: [u16; 2]) -> Option<LumenQuadInstance> {
    let [l, t, r, b] = bounds;
    let x0 = l.max(0.0);
    let y0 = t.max(0.0);
    let x1 = r.min(f32::from(pane[0]));
    let y1 = b.min(f32::from(pane[1]));
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let (color, a) = soil.pigment(verge);
    let gradient = |y: f32| 1.05 - 0.11 * ((y - t) / (b - t)).clamp(0.0, 1.0);
    let [tr, tg, tb] = color.map(|v| v * gradient(y0));
    let [br, bg, bb] = color.map(|v| v * gradient(y1));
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
        ta: a,
        br,
        bg,
        bb,
        ba: a,
        flags: 0,
    })
}

/// Append after native terrain and before sprites. Every accepted edge and
/// corner is selected as a whole budgeted group; no partial-color rectangles
/// or guessed branches. Input carries the transport owner's observed counts.
pub fn append(
    side: u16,
    camera: Camera,
    pane: [u16; 2],
    edges: impl IntoIterator<Item = ObservedEdge>,
    mut sample: impl FnMut(u16, u16) -> Option<EntropyCell>,
    out: &mut Vec<LumenQuadInstance>,
) -> RoadStats {
    let mut stats = RoadStats::default();
    let capacity = MAX_FRAME_QUADS.saturating_sub(out.len()).min(MAX_QUADS);
    let pitch = camera.pitch();
    if capacity < 6 || side == 0 || pane.contains(&0) || pitch < MIN_PITCH {
        return stats;
    }
    let origin = camera.origin(pane);
    let at = |(x, y): Tile| {
        [
            origin[0] + (f32::from(x) + 0.5) * pitch,
            origin[1] + (f32::from(y) + 0.5) * pitch,
        ]
    };
    let mut reviewed = BTreeMap::<(Tile, Tile), u16>::new();
    for (mut a, mut b, passes) in edges.into_iter().take(MAX_SCAN) {
        if passes < MIN_TRAFFIC
            || a.0 >= side
            || a.1 >= side
            || b.0 >= side
            || b.1 >= side
            || u32::from(a.0.abs_diff(b.0)) + u32::from(a.1.abs_diff(b.1)) != 1
        {
            continue;
        }
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        let [p, q] = [at(a), at(b)];
        let vis = (0..2).all(|i| {
            p[i].min(q[i]) - pitch * 0.23 < f32::from(pane[i])
                && p[i].max(q[i]) + pitch * 0.23 > 0.0
        });
        if !vis {
            continue;
        }
        // Duplicate input cannot sum up to manufacture more verified traffic.
        let count = reviewed.entry((a, b)).or_default();
        *count = (*count).max(passes);
    }
    let mut reviewed: Vec<_> = reviewed.into_iter().collect();
    reviewed.sort_unstable_by_key(|&((a, b), count)| (std::cmp::Reverse(count), a, b));
    let mut cells = BTreeMap::new();
    let mut get = |t: Tile| *cells.entry(t).or_insert_with(|| sample(t.0, t.1));
    let mut joins = BTreeMap::<Tile, Surface>::new();
    let mut segments = Vec::new();
    let mut budget = capacity;
    for ((a, b), passes) in reviewed {
        let added = usize::from(!joins.contains_key(&a)) + usize::from(!joins.contains_key(&b));
        let cost = 2 + 2 * added;
        if cost > budget {
            continue;
        }
        let (Some(high), Some(low)) = (get(a), get(b)) else {
            continue;
        };
        if !stable_ground(high)
            || !stable_ground(low)
            || high.elevation_cm.abs_diff(low.elevation_cm) > MAX_USE_GRADE_CM
        {
            continue;
        }
        let [soil_a, soil_b] = [Surface::new(high, passes), Surface::new(low, passes)];
        // First entries are strongest, so shared pads consume only one
        // intensity and never get successively painted darker at T-junctions.
        joins.entry(a).or_insert(soil_a);
        joins.entry(b).or_insert(soil_b);
        segments.push((a, b, soil_a.midpoint(soil_b)));
        budget -= cost;
        if budget < 2 {
            break;
        }
    }
    let start = out.len();
    for (verge, radius) in [(true, 0.188 * pitch), (false, 0.116 * pitch)] {
        for (&tile, &soil) in &joins {
            let p = at(tile);
            if let Some(q) = quad(bounds_for(p, p, radius), soil, verge, pane) {
                out.push(q);
            }
        }
        for &(a, b, soil) in &segments {
            if let Some(q) = quad(bounds_for(at(a), at(b), radius), soil, verge, pane) {
                out.push(q);
            }
        }
    }
    stats.edges = segments.len();
    stats.junctions = joins.len();
    stats.quads = out.len() - start;
    stats
}

#[cfg(test)]
mod tests {
    use super::*;
    fn soil() -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            elevation_cm: 20,
            ..Default::default()
        }
    }
    #[test]
    fn exact_corner_has_connected_core_without_duplicate_nodes_or_inferred_branches() {
        let pane = [512, 512];
        let camera = Camera::fit(32, pane);
        let a = (14, 13);
        let b = (15, 13);
        let c = (15, 14);
        let mut q = Vec::new();
        let count = append(
            32,
            camera,
            pane,
            [(a, b, 3), (b, c, 3), (a, b, 3), (c, (16, 14), 1)],
            |_, _| Some(soil()),
            &mut q,
        );
        assert_eq!(
            count,
            RoadStats {
                edges: 2,
                junctions: 3,
                quads: 10
            }
        );
        let (core_pad, core_east, core_south) = (q[6], q[8], q[9]);
        assert_eq!(core_east.x1, core_pad.x0);
        assert_eq!(core_south.y0, core_pad.y1);
        assert!(q
            .iter()
            .all(|g| g.flags == 0 && g.x1 <= 256.0 && g.y1 < 256.0));
    }

    #[test]
    fn unsafe_lived_tiles_and_discontinuous_edges_do_not_emit() {
        let pane = [384, 384];
        let camera = Camera::fit(16, pane);
        let a = (3, 3);
        let b = (4, 3);
        for bad in [
            EntropyCell {
                water_mu: 1,
                ..soil()
            },
            EntropyCell {
                ice_mu: 1,
                ..soil()
            },
            EntropyCell {
                lava_mu: 1,
                ..soil()
            },
            EntropyCell {
                burning: true,
                ..soil()
            },
            EntropyCell {
                temp_d10: 361,
                ..soil()
            },
            EntropyCell {
                elevation_cm: 166,
                ..soil()
            },
        ] {
            let mut q = Vec::new();
            let result = append(
                16,
                camera,
                pane,
                [(a, b, 9), ((9, 8), (10, 10), 9), ((15, 15), (16, 15), 9)],
                |x, _| Some(if x == 4 { bad } else { soil() }),
                &mut q,
            );
            assert_eq!(result, RoadStats::default());
        }
    }

    #[test]
    fn large_path_network_is_batched_to_hard_quota_and_clipped() {
        let pane = [512, 256];
        let camera = Camera::fit(32, pane);
        let pairs = (0..32).flat_map(|y| (0..31).map(move |x| ((x, y), (x + 1, y), 4)));
        let mut q = Vec::new();
        let result = append(32, camera, pane, pairs, |_, _| Some(soil()), &mut q);
        assert!(result.quads <= MAX_QUADS && result.quads >= MAX_QUADS - 6);
        assert!(q
            .iter()
            .all(|k| k.x0 >= 128.0 && k.x1 <= 384.0 && k.y0 >= 0.0 && k.y1 <= 256.0));
        let mut full = vec![q[0]; MAX_FRAME_QUADS - 5];
        assert_eq!(
            append(
                32,
                camera,
                pane,
                [((1, 1), (1, 2), 3)],
                |_, _| Some(soil()),
                &mut full
            )
            .quads,
            0
        );
    }
}
