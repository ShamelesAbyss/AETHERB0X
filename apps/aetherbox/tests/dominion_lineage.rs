// SPDX-License-Identifier: Apache-2.0
//! Exercise real journal commands, live towns and their paid decisions.
use aetherbox::{
    civilizations::{Culture, Decree, MaritimeKind, VoyageError, VoyagePurpose},
    journal::{Command, Journal, JournalError},
    lineage::Lineage,
    local_checkpoint_payload::{capture_local_payload, reopen_local_payload},
    Preset, Tool, World,
};

fn session(peaceful: bool, independent: bool) -> (Journal, World) {
    (
        Journal::new_dominion(9181, Preset::Watershed, 64, peaceful, independent).unwrap(),
        World::new_dominion(9181, Preset::Watershed, 64, peaceful, independent).unwrap(),
    )
}

fn found_four(j: &mut Journal, w: &mut World, humans_only: bool) {
    for (culture, x, y) in [
        (Culture::Verdant, 31, 33),
        (Culture::Stonekin, 34, 29),
        (Culture::Emberborn, 28, 29),
        (Culture::Dawnfolk, 33, 23),
    ] {
        let culture = if humans_only {
            Culture::Dawnfolk
        } else {
            culture
        };
        j.commit(w, Command::Found { culture, x, y }).unwrap();
    }
}

fn step(j: &mut Journal, w: &mut World, ticks: u64) {
    for _ in 0..ticks {
        j.advance(w).unwrap();
    }
}

fn same(expected: &World, actual: &World) {
    assert!(expected.canonical_bytes().unwrap() == actual.canonical_bytes().unwrap());
    assert_eq!(
        expected.civilizations().dominion_law(),
        actual.civilizations().dominion_law()
    );
    for a in expected.civilizations().workers() {
        assert_eq!(expected.descent(a.id), actual.descent(a.id));
        assert_eq!(expected.lineage(a.id), actual.lineage(a.id));
        assert_eq!(
            expected.founding_house(a.town),
            actual.founding_house(a.town)
        );
    }
}

#[test]
fn household_register_survives_cold_cache_and_rolling_continuation() {
    let (mut j, mut w) = session(true, true);
    found_four(&mut j, &mut w, false);
    let peoples = [Lineage::Elf, Lineage::Dwarf, Lineage::Orc, Lineage::Human];
    for id in 1..=20 {
        assert_eq!(w.lineage(id), Some(peoples[((id - 1) / 5) as usize]));
        assert_eq!(w.descent(id).unwrap().parent, None);
    }
    assert_eq!(w.town_lineage(0), None);
    assert_eq!(w.founding_house(u32::MAX), None);
    assert_eq!(w.lineage(0), None);
    assert_eq!(w.lineage(u32::MAX), None);
    for kind in Lineage::ALL {
        assert_eq!(Lineage::from_culture(kind.culture()), kind);
    }
    // The council now waits for a surplus, housing and a viable farm site.
    step(&mut j, &mut w, 128);
    assert!(w.civilizations().workers().len() > 20);
    assert!(w.civilizations().towns().len() > 4);
    for a in w.civilizations().workers() {
        let root = w.founding_house(a.town).unwrap();
        let d = w.descent(a.id).unwrap();
        assert_eq!(w.town_lineage(a.town), Some(d.species));
        assert_eq!(w.town_lineage(root), Some(d.species));
        assert!((1..=4).contains(&root));
        if a.id > 20 {
            // Before the first generation reaches maturity, only the actual
            // original founders can have children, even at a new hall.
            let parent = d.parent.unwrap();
            assert!((1..=20).contains(&parent));
            assert_eq!(d.species, peoples[((parent - 1) / 5) as usize]);
            assert!(d.born.is_some_and(|tick| tick <= w.tick()));
        }
    }
    let portable = j.encode();
    let payload = capture_local_payload(&w, &j).unwrap();
    let mut rolling = j.new_rolling_copy(&w).unwrap();
    let (mut j2, mut cache) = reopen_local_payload(&portable, &payload, |abj, frame| {
        abj == portable && frame == payload
    })
    .unwrap();
    let (mut j3, mut cold) = Journal::reopen(&portable).unwrap();
    assert!(portable == j3.encode());
    same(&w, &cache);
    same(&w, &cold);
    step(&mut rolling, &mut w, 12);
    step(&mut j2, &mut cache, 12);
    step(&mut j3, &mut cold, 12);
    let frame = rolling.encode_rolling().unwrap();
    let (mut j4, mut resumed) = Journal::reopen_rolling(&frame, |f| f == frame).unwrap();
    same(&w, &cache);
    same(&w, &cold);
    same(&w, &resumed);
    step(&mut rolling, &mut w, 8);
    step(&mut j4, &mut resumed, 8);
    same(&w, &resumed);
    assert_eq!(w.civilizations().campaign_counts(), (0, 0));
}

#[test]
fn laws_are_bound_to_the_owner_and_historical_flags_remain_distinct() {
    for (peaceful, independent, flags) in [
        (false, true, 0xa1),
        (false, false, 0xb1),
        (true, true, 0xe1),
        (true, false, 0xf1),
    ] {
        let (mut j, w) = session(peaceful, independent);
        let (_, mut other) = session(peaceful, !independent);
        let bytes = j.encode();
        assert_eq!(bytes[15], flags);
        let (_, copy) = Journal::reopen(&bytes).unwrap();
        assert_eq!(copy.independent_civilizations(), independent);
        assert_eq!(copy.civilizations().peaceful(), peaceful);
        assert_ne!(
            w.civilizations().state_hash(),
            other.civilizations().state_hash()
        );
        assert!(matches!(
            j.advance(&mut other),
            Err(JournalError::WorldMismatch)
        ));
        assert_eq!(other.tick(), 0);
        assert!(capture_local_payload(&other, &j).is_err());
        assert!(j.new_rolling_copy(&other).is_err());
        let (base, tail) = j.new_rolling_copy(&w).unwrap().rolling_parts().unwrap();
        assert_eq!((base[8 + 15], tail[15]), (flags, flags));
        let (_, r) =
            Journal::reopen_rolling_parts(&base, &tail, |a, b| a == &*base && b == tail).unwrap();
        same(&w, &r);
    }
    let mut j = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
    let mut w = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
    found_four(&mut j, &mut w, false);
    assert_eq!(w.civilizations().dominion_law(), None);
    assert_eq!(w.descent(1), None);
    assert_ne!(w.lineage(1), w.lineage(5));
    assert_eq!(j.encode()[15], 0x81);
    let mut bad = j.encode();
    bad[15] |= 0x10;
    assert!(matches!(Journal::reopen(&bad), Err(JournalError::Envelope)));
    step(&mut j, &mut w, 8);
    let bytes = j.encode();
    let (copy, world) = Journal::reopen(&bytes).unwrap();
    assert!(bytes == copy.encode());
    same(&w, &world);
}

#[test]
fn independent_human_houses_can_muster_against_one_another() {
    let (mut j, mut w) = session(false, true);
    found_four(&mut j, &mut w, true);
    for _ in 0..320 {
        j.advance(&mut w).unwrap();
        if let Some(order) = w.civilizations().campaigns().first() {
            assert_ne!(
                w.founding_house(order.origin),
                w.founding_house(order.target)
            );
            assert_eq!(w.town_lineage(order.origin), Some(Lineage::Human));
            assert_eq!(w.town_lineage(order.target), Some(Lineage::Human));
            assert!(order.food > 0 && !order.roster.is_empty());
            let (_, copy) = Journal::reopen(&j.encode()).unwrap();
            same(&w, &copy);
            return;
        }
    }
    panic!("expected a paid campaign between rival human kingdoms");
}

#[test]
fn allied_ports_accept_a_permanent_foreign_family_only_with_integration() {
    for independent in [true, false] {
        let (mut j, mut w) = session(true, independent);
        for (x, culture) in [(28, Culture::Verdant), (34, Culture::Dawnfolk)] {
            j.commit(&mut w, Command::Found { culture, x, y: 29 })
                .unwrap();
        }
        j.commit(&mut w, Command::SetCivicExpansion(false)).unwrap();
        let preview = |w: &World| w.voyage_preview(1, 2, VoyagePurpose::Migration).blocker;
        assert_eq!(preview(&w), Some(VoyageError::IncompatibleTowns));
        j.commit(
            &mut w,
            Command::Decree {
                a: 1,
                b: 2,
                kind: Decree::Alliance,
            },
        )
        .unwrap();
        step(&mut j, &mut w, 21);
        if independent {
            assert_ne!(w.capital_of(1), w.capital_of(2));
            assert_eq!(preview(&w), Some(VoyageError::IncompatibleTowns));
            continue;
        }
        assert_eq!(w.capital_of(1), w.capital_of(2));
        // Existing docks, a carved waterway, a paid voyage and a child born
        // in the receiving port. No test-only insertion or roster mutation.
        for x in 29..34 {
            for tool in [Tool::Lower; 6].into_iter().chain([Tool::Rain; 5]) {
                j.commit(&mut w, Command::Terrain { x, y: 29, tool })
                    .unwrap();
            }
        }
        j.commit(
            &mut w,
            Command::Voyage {
                origin: 1,
                destination: 2,
            },
        )
        .unwrap();
        let parent = w.civilizations().voyages()[0].passenger;
        assert_eq!(w.lineage(parent), Some(Lineage::Elf));
        step(&mut j, &mut w, 3);
        let (mut severed, mut returned) = Journal::reopen(&j.encode()).unwrap();
        severed
            .commit(
                &mut returned,
                Command::Decree {
                    a: 1,
                    b: 2,
                    kind: Decree::Dissolve,
                },
            )
            .unwrap();
        step(&mut severed, &mut returned, 4);
        assert!(returned
            .civilizations()
            .maritime_events()
            .any(|e| e.passenger == parent && e.kind == MaritimeKind::Returned));
        step(&mut j, &mut w, 3);
        assert!(w
            .civilizations()
            .maritime_events()
            .any(|e| e.passenger == parent && e.kind == MaritimeKind::Arrived));
        assert_eq!(w.town_lineage(2), Some(Lineage::Human));
        // Include the second staggered household birth after the crossing.
        step(&mut j, &mut w, 21);
        let child = w
            .civilizations()
            .workers()
            .iter()
            .find(|a| a.town == 2 && w.descent(a.id).unwrap().parent == Some(parent))
            .unwrap();
        assert_eq!(w.lineage(child.id), Some(Lineage::Elf));
        let (_, cold) = Journal::reopen(&j.encode()).unwrap();
        same(&w, &cold);
    }
}
