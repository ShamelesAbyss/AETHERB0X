// SPDX-License-Identifier: Apache-2.0
//! A flower tossed between a young ward and their recorded guardian.
//! A silent gesture, never a trade, birth, inventory change or family claim.
use super::{Garden, Quad, F};
use crate::{chronicle::TICKS_PER_YEAR, kinship::FamilyChange, studio_view::StudioOverlay};

const COST: usize = 5;

impl Garden<'_> {
    /// Paint at most one encounter using already projected, admitted actors.
    /// No population reconstruction or scan through old household history.
    pub(crate) fn greet(
        &self,
        visible: impl Fn(u64) -> Option<StudioOverlay>,
        out: &mut Vec<Quad>,
    ) {
        if self.pitch < 60. || out.len() + COST > 12_550 {
            return;
        }
        let Some((_, events)) = self.world.family_history() else {
            return;
        };
        let actor = |id: u32| {
            let o = visible((3_u64 << 60) | u64::from(id))?;
            if self.world.civilizations().campaign_role(id).is_some() {
                return None;
            }
            let [x, y] = std::array::from_fn(|i| self.origin[i] + o.feet[i] * self.pitch);
            let margin = 0.35 * self.pitch;
            (x > margin
                && x + margin < f32::from(self.pane[0])
                && y > 1.12 * self.pitch
                && y < f32::from(self.pane[1]))
            .then_some(o)
        };
        for event in events.iter().rev().take(128) {
            if self.world.tick().saturating_sub(event.tick) >= 16 * TICKS_PER_YEAR {
                break;
            }
            let FamilyChange::Birth {
                resident,
                guardian: Some(adult),
            } = event.change
            else {
                continue;
            };
            let (Some(ward), Some(guardian)) = (actor(resident), actor(adult)) else {
                continue;
            };
            let [x, y] = ward.feet;
            let dx = guardian.feet[0] - x;
            let dy = guardian.feet[1] - y;
            let distance = (dx * dx + dy * dy).sqrt();
            // Fade through the near and far edges, so a passing pair does
            // not flicker between a visible gift and two unrelated silhouettes.
            let alpha = ((distance - 0.31) * 5.)
                .min((2. - distance) * 3.)
                .clamp(0., 1.);
            if alpha == 0. {
                continue;
            }
            let time = (self.time - (event.tick % 8) as f32).rem_euclid(8.) / 8.;
            let crop = match adult % 3 {
                0 => [1., 1., 15., 10.],
                1 => [17., 0., 31., 9.],
                _ => [1., 17., 15., 26.],
            };
            let from = [x + dx * 0.14 / distance, y - 0.39 * ward.size_tiles];
            let to = [
                guardian.feet[0] - dx * 0.14 / distance,
                guardian.feet[1] - 0.39 * guardian.size_tiles,
            ];
            for [x, y] in [from, to] {
                self.sprite(
                    out,
                    F::Bloom,
                    crop,
                    [x, y, 0.155, 0.105],
                    [1.2, 1.2, 1.2, alpha],
                );
            }
            let travel = ((time - 0.09) / 0.78).clamp(0., 1.);
            for i in (0..3).rev() {
                let t = (travel - 0.071 * i as f32).max(0.);
                let lift = 4. * t * (1. - t);
                let x = from[0] + (to[0] - from[0]) * t + 0.17 * lift;
                let y = from[1] + (to[1] - from[1]) * t - 0.71 * lift;
                if i == 0 {
                    let size = 0.16 + 0.13 * lift;
                    self.sprite(
                        out,
                        F::Bloom,
                        crop,
                        [x, y, size, size * 0.68],
                        [1.3, 1.3, 1.3, alpha * lift.min(0.25) * 4.],
                    );
                } else {
                    let size = 0.09 - 0.019 * i as f32;
                    self.sprite(
                        out,
                        F::Bloom,
                        [6., 18., 11., 22.],
                        [x, y, size, size],
                        [1.2, 0.9, 0.71, alpha * lift * 4. * travel * (1. - travel)],
                    );
                }
            }
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        civilizations::Culture,
        journal::{Command, Journal},
        presentation::scene_overlays,
        studio::StudioAtlas,
        view::Camera,
        Preset, World,
    };

    #[test]
    fn the_actual_adoption_gates_both_sleeves_and_the_toss() {
        let mut world = World::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap();
        let mut journal = Journal::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap();
        for (culture, x, y) in [
            (Culture::Verdant, 31, 33),
            (Culture::Stonekin, 34, 29),
            (Culture::Emberborn, 28, 29),
            (Culture::Dawnfolk, 33, 23),
        ] {
            journal
                .commit(&mut world, Command::Found { culture, x, y })
                .unwrap();
        }
        for _ in 0..32 {
            journal.advance(&mut world).unwrap();
        }
        let atlas = StudioAtlas::bake(9181).unwrap();
        let mut camera = Camera::explore(64, [960; 2]);
        camera.focus(64, [960; 2], [25, 31], Some(4.5));
        let bytes = world.canonical_bytes().unwrap();
        let scene = scene_overlays(&world);
        let actor = |id: u32| {
            *scene
                .iter()
                .find(|o| o.stable_id == ((3u64 << 60) | u64::from(id)))
                .unwrap()
        };
        let ward = actor(28);
        let guardian = actor(15);
        assert!(world.family_history().unwrap().1.iter().any(|e| matches!(
            e.change,
            FamilyChange::Birth {
                resident: 28,
                guardian: Some(15)
            }
        )));
        let render = |adult: StudioOverlay, p, near: bool| {
            let cam = if near {
                camera
            } else {
                Camera::fit(64, [960; 2])
            };
            let bed = Garden::new(&world, &atlas, cam, [960; 2], p, 0).unwrap();
            let mut out = Vec::new();
            bed.greet(
                |id| [ward, adult].into_iter().find(|a| a.stable_id == id),
                &mut out,
            );
            out
        };
        let early = render(guardian, 0., true);
        assert_eq!(early.len(), COST);
        assert_eq!(early, render(guardian, 0., true));
        assert_ne!(early, render(guardian, 1., true));
        assert!(render(guardian, 1., false).is_empty());
        // A bystander at the exact same feet is never a substitute.
        assert!(render(
            StudioOverlay {
                stable_id: actor(1).stable_id,
                ..guardian
            },
            1.,
            true
        )
        .is_empty());
        assert!(render(
            StudioOverlay {
                feet: [27.3, 30.3],
                ..guardian
            },
            1.,
            true
        )
        .is_empty());
        let mut crowded = vec![early[0]; 12550 - COST + 1];
        Garden::new(&world, &atlas, camera, [960; 2], 0., 0)
            .unwrap()
            .greet(|_| panic!("no room to look up a pair"), &mut crowded);
        assert_eq!(crowded.len(), 12550 - COST + 1);
        assert_eq!(bytes, world.canonical_bytes().unwrap());
    }
}
