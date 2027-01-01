// SPDX-License-Identifier: Apache-2.0
//! Show the two or three real animals sheltering on one Worldforge tile.
//! Only the visible sprites move. Inspection, pathfinding and census use the
//! unmodified tile, even when a fawn stands beside a larger adult.
use crate::studio_view::StudioOverlay;
use std::collections::BTreeMap;

type Tile = (u16, u16);

#[derive(Default)]
struct Group {
    indices: [usize; 3],
    len: usize,
}

#[derive(Default)]
struct Poses {
    weight: f32,
    tiles: BTreeMap<Tile, Group>,
}

impl Poses {
    fn add(&mut self, tile: Tile, index: usize) {
        if self.weight <= 0. {
            return;
        }
        let group = self.tiles.entry(tile).or_default();
        if let Some(slot) = group.indices.get_mut(group.len) {
            *slot = index;
        }
        group.len += 1;
    }

    fn apply(self, actors: &mut [StudioOverlay]) {
        for group in self.tiles.into_values() {
            // Bestiary traversal is in stable ID order. Never give the
            // rear position to a different animal just because it turned.
            // Anything beyond the native three stays on the original pivot.
            let offsets: &[(f32, f32)] = match group.len {
                2 => &[(-0.29, -0.18), (0.29, 0.)],
                3 => &[(-0.30, 0.), (0., -0.43), (0.30, 0.)],
                _ => continue,
            };
            for (&i, &(dx, dy)) in group.indices.iter().zip(offsets) {
                actors[i].feet[0] += dx * self.weight;
                actors[i].feet[1] += dy * self.weight;
            }
        }
    }
}

pub(super) struct Herds {
    previous: Poses,
    current: Poses,
}

impl Herds {
    pub(super) fn new(pitch: f32, progress: f32) -> Self {
        // Use MotionTrack's smoothstep on both occupied tiles. This also
        // lets a resting animal ease back to the center as its neighbor leaves.
        let p = if progress.is_finite() {
            progress.clamp(0., 1.)
        } else {
            0.
        };
        let t = p * p * (3. - 2. * p);
        let zoom = ((pitch - 12.) / 16.).clamp(0., 1.);
        Self {
            previous: Poses {
                weight: zoom * (1. - t),
                ..Default::default()
            },
            current: Poses {
                weight: zoom * t,
                ..Default::default()
            },
        }
    }

    pub(super) fn observe(&mut self, old: Tile, new: Tile, index: usize) {
        // Discontinuities snap in MotionTrack, so an old group on the far
        // side of the world must not pull a newly placed animal sideways.
        let last = if old.0.abs_diff(new.0) <= 1 && old.1.abs_diff(new.1) <= 1 {
            old
        } else {
            new
        };
        self.previous.add(last, index);
        self.current.add(new, index);
    }

    pub(super) fn place(self, actors: &mut [StudioOverlay]) {
        self.previous.apply(actors);
        self.current.apply(actors);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bestiary::Kind,
        presentation::{scene_overlays, visible_overlays},
        view::Camera,
        Preset, World,
    };

    #[test]
    fn a_real_group_is_readable_at_close_range_without_changing_the_world() {
        let mut w = World::new_dominion(9181, Preset::ShatteredSeas, 64, false, true).unwrap();
        let (x, y) = (4..60)
            .flat_map(|y| (4..60).map(move |x| (x, y)))
            .find(|&(x, y)| w.cell(x, y).is_some_and(|c| Kind::AbyssShoal.suitable(c)))
            .unwrap();
        let pane = [960, 960];
        let mut camera = Camera::explore(w.side(), pane);
        camera.focus(w.side(), pane, [x, y], Some(5.));
        for n in 1..=3 {
            w.spawn(Kind::AbyssShoal, x, y).unwrap();
            let saved = w.canonical_bytes().unwrap();
            let animals = |rows: Vec<StudioOverlay>| {
                rows.into_iter()
                    .filter(|a| a.stable_id >> 60 == 4)
                    .collect::<Vec<_>>()
            };
            let plain = animals(scene_overlays(&w));
            let close = animals(visible_overlays(&w, camera, pane, 1.));
            assert_eq!(close.len(), n);
            for (i, o) in close.iter().enumerate() {
                assert_eq!(o.stable_id, plain[i].stable_id);
                assert_eq!(o.feet.map(|v| v.floor() as u16), [x, y]);
                if n == 1 {
                    assert_eq!(o.feet, plain[i].feet);
                }
                for peer in &close[..i] {
                    assert!((peer.feet[0] - o.feet[0]).hypot(peer.feet[1] - o.feet[1]) > 0.48);
                }
            }
            assert_eq!(w.canonical_bytes().unwrap(), saved);
        }
    }

    #[test]
    fn the_remaining_animal_recenters_smoothly_when_a_pair_parts() {
        let mut w = World::new_dominion(9181, Preset::ShatteredSeas, 64, false, true).unwrap();
        let (x, y) = (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .find(|&(x, y)| w.cell(x, y).is_some_and(|c| Kind::AbyssShoal.suitable(c)))
            .unwrap();
        w.spawn(Kind::AbyssShoal, x, y).unwrap();
        let mut actor = scene_overlays(&w)
            .into_iter()
            .find(|a| a.stable_id >> 60 == 4)
            .unwrap();
        actor.feet = [2.5, 2.95];
        let at = |p, pitch, from| {
            let mut groups = Herds::new(pitch, p);
            groups.observe((2, 2), (2, 2), 0);
            groups.observe(from, (3, 2), 1);
            let mut actors = [actor, actor];
            groups.place(&mut actors);
            actors[0].feet[0]
        };
        assert!((at(0., 32., (2, 2)) - 2.21).abs() < 0.001);
        assert!((at(0.5, 32., (2, 2)) - 2.355).abs() < 0.001);
        assert_eq!(at(1., 32., (2, 2)), 2.5);
        assert_eq!(at(0., 12., (2, 2)), 2.5);
        assert_eq!(at(0., 32., (13, 2)), 2.5);
    }
}
