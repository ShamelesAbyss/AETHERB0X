// SPDX-License-Identifier: Apache-2.0
//! Indoor rest puts several residents on the same tile. At street level,
//! stand them along their doorstep without displacing the walk to that door.
use crate::{
    civilizations::{CivicRole, Civilizations, Worker},
    studio_view::StudioOverlay,
};
use std::collections::BTreeMap;

type Tile = (u16, u16);
const MAX_TILES: usize = 256;

#[derive(Default)]
struct Group {
    indices: [usize; 6],
    len: usize,
}

#[derive(Default)]
pub(super) struct Doorsteps {
    groups: BTreeMap<Tile, Group>,
}

impl Doorsteps {
    pub(super) fn observe(
        &mut self,
        civ: &Civilizations,
        person: &Worker,
        previous: Tile,
        civilian: bool,
        index: usize,
    ) {
        let tile = (person.x, person.y);
        // Reserve both ends of every walk, even when a pause has snapped
        // interpolation to the endpoint. Never shift a worker under a parcel.
        if previous != tile {
            self.record(previous, None);
        }
        let resting = previous == tile
            && civilian
            && civ
                .task(person.id)
                .is_some_and(|t| t.role == CivicRole::Rest && t.target == tile && t.units == 0)
            && civ.build_load(person.id).is_none();
        self.record(tile, resting.then_some(index));
    }

    fn record(&mut self, tile: Tile, actor: Option<usize>) {
        if self.groups.len() >= MAX_TILES && !self.groups.contains_key(&tile) {
            return;
        }
        let g = self.groups.entry(tile).or_default();
        if let (Some(index), Some(slot)) = (actor, g.indices.get_mut(g.len)) {
            *slot = index;
            g.len += 1;
        } else {
            // Keep original lanes for the entire group on overflow or
            // mixed use. Do not hide, duplicate or replace a resident.
            g.len = g.indices.len() + 1;
        }
    }

    pub(super) fn place(self, actors: &mut [StudioOverlay]) {
        for ((x, y), group) in self.groups {
            // Inward-facing neighbours flank the front door. Rear boots
            // stay in front of the roof in studio_view's depth ordering.
            let slots: &[(f32, f32)] = match group.len {
                2 => &[(0.18, 0.90), (0.82, 0.94)],
                3 => &[(0.09, 0.96), (0.50, 0.60), (0.91, 0.96)],
                4 => &[(0.05, 0.60), (0.22, 0.98), (0.78, 0.98), (0.95, 0.60)],
                5 => &[
                    (0.06, 0.98),
                    (0.23, 0.60),
                    (0.5, 0.98),
                    (0.77, 0.60),
                    (0.94, 0.98),
                ],
                6 => &[
                    (0.05, 0.60),
                    (0.17, 0.98),
                    (0.44, 0.60),
                    (0.56, 0.98),
                    (0.83, 0.60),
                    (0.95, 0.98),
                ],
                _ => continue,
            };
            let mut indices = group.indices;
            let row = &mut indices[..group.len];
            row.sort_unstable_by_key(|&i| (actors[i].facing_left, actors[i].stable_id));
            for (&i, &(dx, dy)) in row.iter().zip(slots) {
                actors[i].feet = [f32::from(x) + dx, f32::from(y) + dy];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        civilizations::Culture,
        journal::{Command, Journal},
        presentation::{phased_overlays, visible_overlays},
        studio::StudioFrame,
        view::Camera,
        Preset, World,
    };

    fn stand(id: usize) -> StudioOverlay {
        StudioOverlay {
            stable_id: (3 << 60) | id as u64,
            frame: StudioFrame::RivetCitizen,
            moving: false,
            phase: 0,
            motion: None,
            feet: [3.5, 4.9],
            size_tiles: 0.6,
            facing_left: id % 2 == 0,
            tint: [1.; 4],
        }
    }

    #[test]
    fn same_lane_ids_separate_without_leaving_the_tile_or_changing_order() {
        for n in 1..=7 {
            let mut actors: Vec<_> = (1..=n).map(|id| stand(id * 5)).collect();
            let mut row = Doorsteps::default();
            let mut reversed = Doorsteps::default();
            for i in 0..n {
                row.record((3, 4), Some(i));
                reversed.record((3, 4), Some(n - i - 1));
            }
            let mut back = actors.clone();
            row.place(&mut actors);
            reversed.place(&mut back);
            for (i, a) in actors.iter().enumerate() {
                assert_eq!(a.stable_id, stand((i + 1) * 5).stable_id);
                assert_eq!(a.feet, back[i].feet);
                assert_eq!(a.feet.map(f32::floor), [3., 4.]);
                if n == 1 || n > 6 {
                    assert_eq!(a.feet, [3.5, 4.9]);
                } else {
                    for b in &actors[..i] {
                        assert!((a.feet[0] - b.feet[0]).hypot(a.feet[1] - b.feet[1]) >= 0.38);
                    }
                }
            }
        }
        let mut full = Doorsteps::default();
        let mut actors = [stand(1), stand(2)];
        for x in 0..=MAX_TILES as u16 {
            full.record((x, 4), Some(0));
        }
        full.record((3, 4), Some(1));
        full.record((3, 4), None); // a late walker still reserves the doorway
        assert_eq!(full.groups.len(), MAX_TILES);
        full.place(&mut actors);
        assert_eq!(actors.map(|a| a.feet), [[3.5, 4.9]; 2]);
    }

    #[test]
    fn only_settled_housemates_shift_in_close_views_and_replay_stays_intact() {
        let mut world = World::new_dominion(9181, Preset::Watershed, 64, true, true).unwrap();
        let mut journal = Journal::new_dominion(9181, Preset::Watershed, 64, true, true).unwrap();
        journal
            .commit(
                &mut world,
                Command::Found {
                    culture: Culture::Rivetkin,
                    x: 31,
                    y: 33,
                },
            )
            .unwrap();
        let pane = [540, 960];
        let mut cam = Camera::explore(world.side(), pane);
        let (mut rested, mut walked, mut carried) = (false, false, false);
        for _ in 0..96 {
            journal.advance(&mut world).unwrap();
            let civ = world.civilizations();
            let base = phased_overlays(&world, 0.5);
            for (span, close) in [(48., false), (12., true)] {
                cam.focus(world.side(), pane, [31, 33], Some(span));
                let view = visible_overlays(&world, cam, pane, 0.5);
                for actor in view.iter().filter(|a| a.stable_id >> 60 == 3) {
                    let original = base
                        .iter()
                        .find(|a| a.stable_id == actor.stable_id)
                        .unwrap();
                    let id = actor.stable_id as u32;
                    assert_eq!(actor.frame, original.frame);
                    assert_eq!(actor.tint, original.tint);
                    assert_eq!(actor.facing_left, original.facing_left);
                    assert_eq!(actor.phase, original.phase);
                    assert_eq!(actor.moving, original.moving);
                    walked |= actor.moving;
                    carried |= civ.is_hauling(id);
                    if actor.feet == original.feet {
                        continue;
                    }
                    assert!(close && !actor.moving && !civ.is_hauling(id));
                    assert_eq!(civ.task(id).unwrap().role, CivicRole::Rest);
                    assert!(civ.campaign_role(id).is_none());
                    assert_eq!(actor.feet.map(f32::floor), original.feet.map(f32::floor));
                    let paused = visible_overlays(&world, cam, pane, 1.);
                    assert_eq!(
                        actor.feet,
                        paused
                            .iter()
                            .find(|a| a.stable_id == actor.stable_id)
                            .unwrap()
                            .feet
                    );
                    rested = true;
                }
            }
            if rested && walked && carried {
                break;
            }
        }
        assert!(rested && walked && carried);
        let (_, reopened) = Journal::reopen(&journal.encode()).unwrap();
        assert_eq!(
            world.canonical_bytes().unwrap(),
            reopened.canonical_bytes().unwrap()
        );
    }
}
