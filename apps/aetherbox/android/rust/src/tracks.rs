// SPDX-License-Identifier: Apache-2.0
use aetherbox::{
    bestiary::{Individual, Kind},
    World,
};
use std::fmt::Write;

pub(super) fn describe(world: &World, animal: &Individual, out: &mut String) {
    let Some(signs) = world.habitat_signs(animal.id) else {
        return;
    };
    if let Some((x, y)) = world.animal_previous_tile(animal.id) {
        if (x, y) != (animal.x, animal.y) {
            let _ = writeln!(out, "Last position · {x}, {y} → {}, {}", animal.x, animal.y);
        }
    }
    let need = if signs.exposed {
        if animal.kind == Kind::AbyssShoal
            && world
                .cell(animal.x, animal.y)
                .is_some_and(|c| c.water_mu < 180)
        {
            "Stranded · needs deeper water"
        } else {
            "Exposed · needs refuge"
        }
    } else if signs.temperature_stress {
        "Temperature stress"
    } else if animal.energy < 200 {
        "Low energy"
    } else {
        "Within temperature range"
    };
    let supply = match animal.kind {
        Kind::GloomStalker => {
            if signs.can_feed_here {
                "prey within reach"
            } else {
                "no prey within reach"
            }
        }
        Kind::AetherDrift => {
            if signs.can_feed_here {
                "sunlight available"
            } else {
                "cannot recharge here"
            }
        }
        _ => {
            if signs.can_feed_here {
                "food here"
            } else {
                "cannot feed here"
            }
        }
    };
    let _ = writeln!(out, "{need} · {supply}");
    if signs.nearby_hunters > 0 {
        let _ = writeln!(out, "Gloom Stalkers nearby · {}", signs.nearby_hunters);
    }
    if let Some((x, y)) = signs.refuge {
        let label = if !signs.refuge_has_food {
            "Open passage"
        } else {
            match animal.kind {
                Kind::GloomStalker => "Hunting ground",
                Kind::AetherDrift => "Sunlit passage",
                _ => "Feeding ground",
            }
        };
        let _ = writeln!(
            out,
            "{label} · {x}, {y}  ·  Open exits {}",
            signs.open_exits
        );
    } else {
        let _ = writeln!(out, "No open exit on adjacent tiles");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{inspection_subject, InspectionSubject};
    use aetherbox::{
        journal::{Command, Journal, Receipt},
        powers::{Direction, Power},
        Preset,
    };

    #[test]
    fn tracked_shoal_reports_actual_distress_and_refuge_without_writing_the_save() {
        let start = Journal::new_dominion(9181, Preset::ShatteredSeas, 64, false, true).unwrap();
        let (mut journal, mut world) = Journal::reopen(&start.encode()).unwrap();
        let Receipt::Spawn(id) = journal
            .commit(
                &mut world,
                Command::Spawn {
                    x: 16,
                    y: 34,
                    kind: Kind::AbyssShoal,
                },
            )
            .unwrap()
        else {
            panic!("missing shoal")
        };
        let read = |w: &World| {
            inspection_subject(w, 16, 34, Some(InspectionSubject::Bestiary(id))).unwrap()
        };
        assert!(read(&world).contains("Open exits"));
        for (power, exposed) in [(Power::Dryspell, true), (Power::RainHalo, false)] {
            journal
                .commit(
                    &mut world,
                    Command::Power {
                        x: 16,
                        y: 34,
                        power,
                        direction: Direction::East,
                        brush: None,
                    },
                )
                .unwrap();
            let state = world.canonical_bytes().unwrap();
            let bytes = journal.encode();
            let report = read(&world);
            assert_eq!(report.contains("Stranded"), exposed, "{report}");
            if exposed {
                assert!(report.contains("No open exit"));
            }
            assert!(state == world.canonical_bytes().unwrap());
            assert_eq!(journal.encode(), bytes);
            assert_eq!(read(&Journal::reopen(&bytes).unwrap().1), report);
            for _ in 0..4 {
                journal.advance(&mut world).unwrap();
            }
        }
    }

    fn spawn(journal: &mut Journal, world: &mut World, kind: Kind, x: u16, y: u16) -> u64 {
        match journal
            .commit(world, Command::Spawn { x, y, kind })
            .unwrap()
        {
            Receipt::Spawn(id) => id,
            other => panic!("expected a living animal, got {other:?}"),
        }
    }

    #[test]
    fn stalker_cannot_hunt_diagonally_or_through_floodwater() {
        use aetherbox::Tool;
        let start = Journal::new_dominion(9181, Preset::ShatteredSeas, 64, false, true).unwrap();
        let (mut journal, mut world) = Journal::reopen(&start.encode()).unwrap();
        let hunter = spawn(&mut journal, &mut world, Kind::GloomStalker, 30, 7);
        let read = |w: &World| {
            inspection_subject(w, 30, 7, Some(InspectionSubject::Bestiary(hunter))).unwrap()
        };
        let diagonal = spawn(&mut journal, &mut world, Kind::VerdantStag, 31, 8);
        assert_eq!(world.habitat_signs(diagonal).unwrap().nearby_hunters, 0);
        assert!(read(&world).contains("no prey within reach"));
        let east = spawn(&mut journal, &mut world, Kind::VerdantStag, 31, 7);
        let prey =
            inspection_subject(&world, 31, 7, Some(InspectionSubject::Bestiary(east))).unwrap();
        assert!(prey.contains("Gloom Stalkers nearby · 1"));
        assert!(read(&world).contains("· prey within reach"));
        assert_eq!(world.habitat_signs(hunter).unwrap().open_exits, 4);

        // A full western tile, flooded eastern prey and lava to the south
        // leave only the northern tile as a potential next step.
        for _ in 0..3 {
            spawn(&mut journal, &mut world, Kind::GloomStalker, 29, 7);
        }
        for (x, y, tool) in [(31, 7, Tool::Rain), (30, 8, Tool::Lava)] {
            journal
                .commit(&mut world, Command::Terrain { x, y, tool })
                .unwrap();
        }
        let signs = world.habitat_signs(hunter).unwrap();
        assert_eq!(signs.open_exits, 1);
        assert_eq!(signs.refuge, Some((30, 6)));
        assert!(world.habitat_signs(east).unwrap().exposed);
        let report = read(&world);
        assert!(report.contains("no prey within reach"));
        assert!(report.contains("Open passage · 30, 6"));
        let (_, replay) = Journal::reopen(&journal.encode()).unwrap();
        assert_eq!(read(&replay), report);
    }

    #[test]
    fn pre_worldforge_saves_keep_their_original_inspection() {
        for (start, x, y) in [
            (Journal::new(9181, Preset::BoxWorld, 64), 13, 7),
            (Journal::new_frontier(9181, Preset::Watershed, 64), 15, 6),
            (
                Journal::new_dominion(9181, Preset::Watershed, 64, false, true),
                15,
                6,
            ),
        ] {
            let (mut journal, mut world) = Journal::reopen(&start.unwrap().encode()).unwrap();
            let id = spawn(&mut journal, &mut world, Kind::VerdantStag, x, y);
            let (_, replay) = Journal::reopen(&journal.encode()).unwrap();
            assert!(replay.habitat_signs(id).is_none());
            let report =
                inspection_subject(&replay, x, y, Some(InspectionSubject::Bestiary(id))).unwrap();
            assert!(report.contains("Bestiary · Verdant Stag"));
            let mut tracks = String::new();
            describe(&replay, replay.bestiary().get(id).unwrap(), &mut tracks);
            assert!(tracks.is_empty());
        }
    }
}
