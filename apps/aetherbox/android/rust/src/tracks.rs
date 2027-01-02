// SPDX-License-Identifier: Apache-2.0
use aetherbox::{
    bestiary::{HabitatSigns, Individual, Kind},
    World,
};
use std::fmt::Write;

pub(super) fn describe_one(world: &World, animal: &Individual, out: &mut String) {
    let organism = animal.organism();
    let _=write!(out,"\nBestiary · {} #{}\nAge: {} ticks  ·  Health: {}  ·  Energy: {}\nLife stage: {:?}  ·  Gait family: {:?}\nDiet: {:?}  ·  Legs: {}\n",
            animal.kind.label(),animal.id,animal.age_ticks,animal.health,animal.energy,
            organism.blueprint.stage,organism.locomotion,organism.diet,organism.leg_count);
    if let Some(signs) = world.habitat_signs(animal.id) {
        describe(world, animal, signs, out);
    }
}

// A tile tap does not choose a specimen from a group. A watch, even an
// expired one, must never resolve through this path.
pub(super) fn describe_tile(world: &World, x: u16, y: u16, out: &mut String) {
    // Bestiary iterates in ID order and enforces at most three per tile.
    let mut here = world
        .bestiary()
        .individuals()
        .filter(|a| (a.x, a.y) == (x, y) && a.health > 0);
    let Some(first) = here.next() else {
        return;
    };
    let Some(second) = here.next() else {
        return describe_one(world, first, out);
    };
    let Some(signs) = world.habitat_signs(first.id) else {
        // Earlier worlds retain the single, lowest-ID specimen report.
        return describe_one(world, first, out);
    };
    let third = here.next();
    let count = if third.is_some() { 3 } else { 2 };
    let _ = writeln!(out, "\nShared tile · {count} animals");
    let mut entry = |animal: &Individual, signs| {
        let _ = writeln!(
            out,
            "\n{} #{} · {}\nHealth {}  ·  Energy {}",
            animal.kind.label(),
            animal.id,
            animal.organism().blueprint.stage.name(),
            animal.health,
            animal.energy
        );
        describe(world, animal, signs, out);
    };
    entry(first, signs);
    for animal in [Some(second), third].into_iter().flatten() {
        if let Some(signs) = world.habitat_signs(animal.id) {
            entry(animal, signs);
        }
    }
}

fn describe(world: &World, animal: &Individual, signs: HabitatSigns, out: &mut String) {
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
    fn shared_meadow_reports_both_stags_without_substituting_a_watch() {
        let raw = crate::ab_android_create_sized(13_762_283_057_876_645_407, 0x270c, false, 64);
        assert!(!raw.is_null());
        // SAFETY: the new host belongs exclusively to this test.
        let mut owner = unsafe { Box::from_raw(raw) };
        let host = &mut *owner;
        for _ in 0..4 {
            host.journal.advance(&mut host.world).unwrap();
        }
        let state = host.world.canonical_bytes().unwrap();
        let bytes = host.journal.encode();
        crate::set_inspection(host, 40, 27);
        assert!(host.selected_creature.is_none() && host.auxiliary_watch.is_none());
        let read = |watched| inspection_subject(&host.world, 40, 27, watched).unwrap();
        let herd = read(None);
        assert!(herd.contains("Shared tile · 2 animals"), "{herd}");
        assert!(herd.contains("Verdant Stag #4 · Mature Adult"), "{herd}");
        assert!(herd.contains("Verdant Stag #7 · Hatchling"), "{herd}");
        assert!(!herd.contains("Tracking"));
        let exact = read(Some(InspectionSubject::Bestiary(7)));
        assert!(exact.contains("Tracking specimen #7") && exact.contains("Verdant Stag #7"));
        assert!(!exact.contains("Verdant Stag #4") && !exact.contains("Shared tile"));
        let stale = read(Some(InspectionSubject::Bestiary(u64::MAX)));
        assert!(stale.contains("is no longer present"));
        assert!(!stale.contains("Verdant Stag") && !stale.contains("Shared tile"));
        assert!(state == host.world.canonical_bytes().unwrap());
        assert_eq!(bytes, host.journal.encode());
        let (_, replay) = Journal::reopen(&bytes).unwrap();
        assert_eq!(inspection_subject(&replay, 40, 27, None).unwrap(), herd);
    }

    #[test]
    fn full_tile_distinguishes_hunter_and_prey_in_id_order() {
        let start = Journal::new_dominion(9181, Preset::ShatteredSeas, 64, false, true).unwrap();
        let (mut journal, mut world) = Journal::reopen(&start.encode()).unwrap();
        let first = spawn(&mut journal, &mut world, Kind::VerdantStag, 31, 7);
        let hunter = spawn(&mut journal, &mut world, Kind::GloomStalker, 31, 7);
        let last = spawn(&mut journal, &mut world, Kind::VerdantStag, 31, 7);
        let report = inspection_subject(&world, 31, 7, None).unwrap();
        assert!(report.contains("Shared tile · 3 animals"), "{report}");
        let a = report.find(&format!("Verdant Stag #{first} ·")).unwrap();
        let b = report.find(&format!("Gloom Stalker #{hunter} ·")).unwrap();
        let c = report.find(&format!("Verdant Stag #{last} ·")).unwrap();
        assert!(a < b && b < c);
        assert!(report[a..b].contains("Gloom Stalkers nearby · 1"));
        assert!(report[b..c].contains("· prey within reach"));
        assert!(report[c..].contains("Gloom Stalkers nearby · 1"));
        assert_eq!(report.matches("Snapshot tick").count(), 1);
        assert_eq!(report.matches("Terrain").count(), 1);
        assert!(report.len() < crate::INSPECTION_CAPACITY);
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
            assert!(!report.contains("Open exits"));
            let single = inspection_subject(&replay, x, y, None).unwrap();
            spawn(&mut journal, &mut world, Kind::VerdantStag, x, y);
            let (_, shared) = Journal::reopen(&journal.encode()).unwrap();
            assert_eq!(inspection_subject(&shared, x, y, None).unwrap(), single);
        }
    }
}
