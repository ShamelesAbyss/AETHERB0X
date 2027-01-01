// SPDX-License-Identifier: Apache-2.0
//! Sand against moss, scree at treelines, and shallow shelves all keep
//! their own tile centers. A narrow wash softens only the common edge.
use super::{Drawing, EntropyCell, LumenQuadInstance, StudioFrame as F};
use crate::studio::{CELL, COLUMNS, GUTTER, INNER, ROWS};
use eidolith::worldforge::cosmogenesis::descriptor::hash_domain;
use eidolith_prometheus::png::ImageRgba;

const LIMIT: usize = 720;

// The auxiliary column holds fourteen pairs of irregular brush tips
// in two orientations. Use integer noise only when the atlas is baked.
pub(crate) fn brush(seed: u64, row: usize) -> ImageRgba {
    let mut image = ImageRgba::new(INNER, INNER, [255, 255, 255, 0]);
    let dice =
        |i: i32, j: i32| (hash_domain(seed, 0x56455247, row as u64 / 2, i, j, 0) >> 56) as i32;
    for u in 0..32i32 {
        for v in 0..32i32 {
            let side = i32::from(v >= 16);
            let at = |scale: i32| {
                let (i, t) = (u / scale, u % scale);
                let n = |k| dice(k, scale + 16 * side);
                (n(i) * (scale - t) + n(i + 1) * t) / scale
            };
            let width = 12 + at(7) / 24 + at(3) / 32;
            let distance = ((2 * v - 31).abs() - 1) * 24 / width;
            let grain = dice(u, 50 + v) - 128;
            let fade = (29 - distance + grain / 22)
                .clamp(0, 28)
                .min(8 * v.min(31 - v));
            let coverage = (fade * fade * (84 - 2 * fade) * 248 / (28 * 28 * 28)) as u8;
            let value = (245 + grain / 12) as u8;
            let (x, y) = if row % 2 == 0 { (u, v) } else { (v, u) };
            image.set(x as usize, y as usize, [value, value, value, coverage]);
        }
    }
    image
}

#[derive(Clone, Copy)]
struct Surface {
    key: F,
    x: u16,
    y: u16,
    top: [f32; 3],
    bottom: [f32; 3],
}
impl Surface {
    fn middle(self) -> [f32; 3] {
        std::array::from_fn(|i| (self.top[i] + self.bottom[i]) * 0.5)
    }
    fn water(self) -> bool {
        matches!(self.key, F::DeepWater | F::Shallows)
    }
}

#[derive(Default)]
pub(super) struct Wash {
    north: Vec<Option<Surface>>,
    west: Option<Surface>,
    strips: Vec<(u32, LumenQuadInstance)>,
}
impl Wash {
    pub(super) fn new(width: u16) -> Self {
        Self {
            north: vec![None; width as usize],
            ..Self::default()
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn sample(
        &mut self,
        column: u16,
        [x, y]: [u16; 2],
        c: EntropyCell,
        key: F,
        top: [f32; 4],
        bottom: [f32; 4],
        bounds: [f32; 4],
        pane: [u16; 2],
        pitch: f32,
    ) {
        use crate::studio::StudioFrame::*;
        // Pigment centers in studio::ground before the light and tide passes.
        let base = match key {
            DeepWater => [57., 163., 185.],
            Shallows => [135., 213., 198.],
            Sand => [233., 197., 138.],
            Meadow => [129., 172., 100.],
            Woodland => [64., 127., 89.],
            Stone => [150., 154., 159.],
            _ => return,
        };
        if c.burning || c.lava_mu != 0 || c.ice_mu != 0 || c.is_pillar {
            return;
        }
        let tint = |v: [f32; 4]| std::array::from_fn(|i| base[i] * v[i]);
        let here = Surface {
            key,
            x,
            y,
            top: tint(top),
            bottom: tint(bottom),
        };
        let slot = &mut self.north[column as usize];
        let above = slot.replace(here).filter(|p| p.y + 1 == y);
        let left = self.west.replace(here).filter(|p| p.y == y && p.x + 1 == x);
        for (vertical, n) in [(true, left), (false, above)] {
            let Some(other) = n else { continue };
            // Preserve the exact bank and its foam. Only join like media.
            if other.water() != here.water() {
                continue;
            }
            let (a, b) = if vertical {
                (here.middle(), other.middle())
            } else {
                (here.top, other.bottom)
            };
            let delta = (0..3).map(|i| (a[i] - b[i]).abs() as u32).max().unwrap();
            if delta < 18 || key == other.key && !here.water() {
                continue;
            }
            let h = (u32::from(x).wrapping_mul(7_919)
                ^ u32::from(y).wrapping_mul(104_729)
                ^ u32::from(vertical))
            .wrapping_mul(0x9e37_79b9);
            let row = (h as usize % (ROWS / 2)) * 2 + usize::from(vertical);
            let [l, t, r, bottom] = bounds;
            let width = pitch * (0.28 + (h >> 28) as f32 * 0.006);
            let rect = if vertical {
                [l - width, t, l + width, bottom]
            } else {
                [l, t - width, r, t + width]
            };
            let u = (COLUMNS - 1) * CELL + GUTTER;
            let v = row * CELL + GUTTER;
            let width = (CELL * COLUMNS) as f32;
            let height = (CELL * ROWS) as f32;
            let uv = [
                u as f32 / width,
                v as f32 / height,
                (u + INNER) as f32 / width,
                (v + INNER) as f32 / height,
            ];
            let [r, g, b] = std::array::from_fn(|i| (a[i] + b[i]) / 496.);
            let color = [r, g, b, 0.93];
            if let Some(q) = (Drawing {
                bounds: rect,
                uv,
                color,
            })
            .clipped(pane)
            {
                self.strips.push(((delta << 24) | (h >> 8), q));
            }
        }
    }
    pub(super) fn append(mut self, out: &mut Vec<LumenQuadInstance>) {
        let quota = LIMIT.min(9800usize.saturating_sub(out.len()));
        if self.strips.len() > quota {
            self.strips
                .select_nth_unstable_by_key(quota, |(r, _)| std::cmp::Reverse(*r));
            self.strips.truncate(quota);
            // Partitioning alone would make the overlap order change on a pan.
            self.strips.sort_unstable_by_key(|(rank, _)| *rank);
        }
        out.extend(self.strips.into_iter().map(|(_, q)| q));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn island_washes_are_repeatable_and_transpose_in_pairs() {
        let a = brush(9181, 2);
        let b = brush(9181, 3);
        assert_eq!(a.data, brush(9181, 2).data);
        assert_ne!(a.data, brush(113, 2).data);
        for x in 0..INNER {
            assert_eq!(a.get(x, 0)[3], 0);
            assert_eq!(a.get(x, 31)[3], 0);
            assert!(a.get(x, 15)[3] > 190);
            for y in 0..INNER {
                assert_eq!(a.get(x, y), b.get(y, x));
            }
        }
    }
    #[test]
    fn preserve_coast_hazards_and_centers() {
        let pair = |a, b, hot| {
            let mut wash = Wash::new(2);
            for (x, k) in [(0, a), (1, b)] {
                let c = EntropyCell {
                    burning: hot && x == 1,
                    ..EntropyCell::default()
                };
                let l = x as f32 * 100.;
                wash.sample(
                    x,
                    [x, 0],
                    c,
                    k,
                    [1.; 4],
                    [1.; 4],
                    [l, 0., l + 100., 100.],
                    [200, 100],
                    100.,
                );
            }
            let mut out = vec![];
            wash.append(&mut out);
            out
        };
        assert!(pair(F::Sand, F::Shallows, false).is_empty());
        assert!(pair(F::Sand, F::Meadow, true).is_empty());
        let q = pair(F::Sand, F::Woodland, false);
        assert_eq!(q.len(), 1);
        assert!(q[0].x0 > 50. && q[0].x1 < 150.);
        assert_eq!(pair(F::DeepWater, F::Shallows, false).len(), 1);
    }
    #[test]
    fn washes_obey_reserved_geometry() {
        let mut wash = Wash::default();
        for i in 0..1000 {
            let q = Drawing {
                bounds: [0., 0., 1., 1.],
                uv: [0., 0., 1., 1.],
                color: [1.; 4],
            }
            .clipped([1, 1])
            .unwrap();
            wash.strips.push((i, q));
        }
        let mut out = vec![];
        wash.append(&mut out);
        assert_eq!(out.len(), LIMIT);
    }
}
