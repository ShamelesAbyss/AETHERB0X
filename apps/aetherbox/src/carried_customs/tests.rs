// SPDX-License-Identifier: Apache-2.0
use super::*;

#[test]
fn legacy_worlds_have_no_inferred_customs() {
    for rules in [crate::Ruleset::V010, crate::Ruleset::V020] {
        let world = World::new_with_ruleset(9181, crate::Preset::BoxWorld, 32, rules).unwrap();
        assert!(world.carried_customs().is_none());
    }
}

fn person(id: u32, guardian: Option<u32>, origin: u32, home: Option<u32>) -> Resident {
    Resident {
        id,
        name: "Eira Slate".into(),
        origin,
        home,
        entered: 0,
        born: guardian.is_some(),
        guardian,
        lost: home.is_none().then_some(8),
        leader: false,
    }
}

#[test]
fn same_name_town_and_motif_cannot_assign_a_guardian() {
    let root = person(1, None, 1, Some(1));
    let mut namesake = person(9, None, 1, Some(1));
    namesake.born = true;
    let child = person(10, Some(9), 1, Some(2));
    let records = trace(vec![root, namesake, child], 0, std::iter::empty()).unwrap();
    assert_eq!(records.traditions.len(), 2);
    assert_eq!(records.traditions[&1].motif, records.traditions[&9].motif);
    assert_eq!(records.traditions[&1].living_towns(), 1);
    assert_eq!(records.traditions[&9].living_towns(), 2);
    assert_eq!(records.carriers[&10].root, 9);
}

#[test]
fn an_arrival_can_teach_a_local_branch_that_survives_the_traveller() {
    use FamilyChange::*;
    let people = vec![
        person(1, None, 1, Some(1)),
        person(2, Some(1), 1, None),
        person(3, Some(2), 2, Some(2)),
    ];
    let event = |tick, change| FamilyEvent {
        tick,
        town: 2,
        change,
    };
    let history = [
        event(
            2,
            Landed {
                resident: 2,
                from: 1,
            },
        ),
        event(
            4,
            Birth {
                resident: 3,
                guardian: Some(2),
            },
        ),
        event(8, Loss { resident: 2 }),
        event(
            8,
            Leadership {
                previous: Some(2),
                next: Some(3),
            },
        ),
    ];
    let records = trace(people.clone(), 0, history.iter().copied()).unwrap();
    let line = &records.traditions[&1];
    assert_eq!(line.events, history[..3]);
    assert_eq!(line.towns[&1].last_exit, Some(history[0]));
    assert_eq!(line.towns[&2].last_exit, Some(history[2]));
    assert_eq!(line.towns[&1].local_learners, 0);
    assert_eq!(line.towns[&2].local_learners, 1);
    assert_eq!(line.towns[&2].living, vec![3]);
    assert_eq!((line.living_towns(), line.deepest_living), (2, 3));
    let short = trace(people, 3, history[3..].iter().copied()).unwrap();
    assert_eq!(short.omitted_events, 3);
    assert_eq!(short.carriers, records.carriers);
    let surviving = &short.traditions[&1];
    assert_eq!(surviving.towns[&2].taught, 1);
    assert!(surviving.events.is_empty());
    assert_eq!(surviving.towns[&1].last_exit, None);
}

#[test]
fn a_lost_line_stays_in_the_record_without_counting_as_present() {
    let people = vec![person(1, None, 1, None), person(2, Some(1), 1, None)];
    let records = trace(people, 0, std::iter::empty()).unwrap();
    let lost = &records.traditions[&1];
    assert_eq!((lost.living_towns(), lost.deepest_living), (0, 0));
    assert_eq!(lost.towns[&1].taught, 1);
    assert_eq!(lost.towns[&1].local_learners, 0);
}

#[test]
fn depth_is_iterative_and_a_broken_link_is_never_promoted_to_founder() {
    let mut people = vec![person(1, None, 1, None)];
    for id in 2..=98340 {
        people.push(person(id, Some(id - 1), 1, (id == 98340).then_some(1)));
    }
    let records = trace(people, 0, std::iter::empty()).unwrap();
    assert_eq!(records.traditions[&1].deepest_living, 98340);
    assert!(trace(vec![person(2, Some(1), 1, Some(1))], 0, std::iter::empty()).is_none());
}
