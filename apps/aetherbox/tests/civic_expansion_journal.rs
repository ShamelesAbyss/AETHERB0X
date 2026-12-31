//! The council obtains no new resident or treasury authority. A native town
//! qualifies by actually growing and working, and the existing migrant walks.
use aetherbox::{
    civilizations::{CivicCheckpointError, Culture, EventKind, MIGRATION_FOOD, MIGRATION_WOOD},
    journal::{Command, Journal, Receipt},
    staged_world_checkpoint::{capture_staged_world, StagedWorldError},
};

#[path = "support/civic_fixture.rs"]
mod fixture;
use fixture::{assert_no_manual_launch, late_founder, renew, CASES, HOME};

#[test]
fn opt_in_council_funds_one_native_migrant_then_replays_exactly() {
    let mut diagnostics = Vec::new();
    let mut launched = None;
    for (seed, founding_tick, pattern) in CASES {
        let (mut j, mut w) = late_founder(seed, founding_tick, pattern);
        assert!(!w.civic_expansion());
        let snapshot = j.encode();
        let (mut control_j, mut control) = Journal::reopen(&snapshot).unwrap();
        assert_eq!(
            j.commit(&mut w, Command::SetCivicExpansion(true)).unwrap(),
            Receipt::CivicExpansionSet(true)
        );
        assert!(w.civic_expansion());
        while w.tick() < 32 {
            if w.tick() % (2 + u64::from(pattern)) == 0 {
                renew(&mut j, &mut w, pattern);
                renew(&mut control_j, &mut control, pattern);
            }
            j.advance(&mut w).unwrap();
            control_j.advance(&mut control).unwrap();
            assert!(!control.civic_expansion());
            assert!(control.migration_status().is_none());
            assert_eq!(control.civilizations().towns().len(), 1);
            let on = w.civilizations().towns()[0];
            let off = control.civilizations().towns()[0];
            if let Some(status) = w.migration_status() {
                assert_eq!(w.tick(), 32);
                assert!(w.civilizations().events().any(|event| {
                    event.tick == 32 && event.town == 1 && event.kind == EventKind::Birth
                }));
                assert_eq!(w.civilizations().towns().len(), 1);
                assert_eq!(status.town_id, 1);
                assert_eq!((status.origin, status.position), (HOME, Some(HOME)));
                assert_eq!(on.food + MIGRATION_FOOD, off.food);
                assert_eq!(on.wood + MIGRATION_WOOD, off.wood);
                assert_eq!(on.residents, off.residents);
                assert_eq!(
                    w.civilizations().workers(),
                    control.civilizations().workers()
                );
                launched = Some((j, w, status, pattern));
                break;
            }
            assert_eq!(on, off);
            assert_eq!(
                w.civilizations().workers(),
                control.civilizations().workers()
            );
            if w.tick() % 32 == 0 {
                let leader = w.civilizations().leader(1).unwrap().worker_id;
                let workers_at_home = w
                    .civilizations()
                    .workers()
                    .iter()
                    .filter(|a| (a.x, a.y) == HOME && a.hp >= 70 && a.id != leader)
                    .count();
                diagnostics.push((
                    seed,
                    founding_tick,
                    pattern,
                    on.residents,
                    on.food,
                    on.wood,
                    workers_at_home,
                ));
            }
        }
        if launched.is_some() {
            break;
        }
    }
    let Some((mut j, mut w, first, pattern)) = launched else {
        panic!("no naturally qualified council proposal (seed/founding tick/rhythm/residents/food/wood/center nonleaders): {diagnostics:?}");
    };

    let active = j.encode();
    assert_no_manual_launch(&active);
    let (mut cold_j, mut cold) = Journal::reopen(&active).unwrap();
    assert!(cold.civic_expansion());
    assert_eq!(cold.migration_status(), Some(first));
    assert_eq!(
        cold.canonical_bytes().unwrap(),
        w.canonical_bytes().unwrap()
    );
    let distance = |a: (u16, u16), b: (u16, u16)| a.0.abs_diff(b.0) + a.1.abs_diff(b.1);
    let required_steps = distance(first.origin, first.destination);
    assert!(required_steps >= 6);
    let mut prev = first.origin;
    let mut moves = 0;
    for _ in 0..20 {
        if w.tick() % 2 == 0 {
            renew(&mut j, &mut w, pattern);
            renew(&mut cold_j, &mut cold, pattern);
        }
        j.advance(&mut w).unwrap();
        cold_j.advance(&mut cold).unwrap();
        assert_eq!(cold.migration_status(), w.migration_status());
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            w.canonical_bytes().unwrap()
        );
        let civ = w.civilizations();
        let actor = civ
            .workers()
            .iter()
            .find(|a| a.id == first.worker_id)
            .unwrap();
        let dest = (actor.x, actor.y);
        let step = distance(prev, dest);
        assert!(step <= 1);
        moves += step;
        if civ.towns().len() == 2 {
            let daughter = civ.towns()[1];
            assert!(moves >= required_steps);
            assert_eq!(first.destination, (daughter.x, daughter.y));
            assert_eq!(
                (daughter.culture, daughter.residents),
                (Culture::Stonekin, 1)
            );
            assert_eq!(actor.town, daughter.id);
            // Completed paid custody does not become a legacy-safe world
            // when its live lease clears and the player turns the council off.
            for (log, world) in [(&mut j, &mut w), (&mut cold_j, &mut cold)] {
                assert!(world.migration_status().is_none());
                assert_eq!(
                    log.commit(world, Command::SetCivicExpansion(false))
                        .unwrap(),
                    Receipt::CivicExpansionSet(false)
                );
                assert!(!world.civic_expansion());
                assert!(matches!(
                    world.civilizations().encode_civic_checkpoint(),
                    Err(CivicCheckpointError::UnsupportedHistory)
                ));
                assert!(matches!(
                    capture_staged_world(world),
                    Err(StagedWorldError::CivicExpansionRequiresJournal)
                ));
            }
            let terminal = j.encode();
            assert_eq!(&terminal[..4], b"ABJ6");
            assert_no_manual_launch(&terminal);
            assert_eq!(cold_j.encode(), terminal);
            let (_, reopened) = Journal::reopen(&terminal).unwrap();
            assert!(!reopened.civic_expansion());
            assert!(reopened.migration_status().is_none());
            let reopened_civic = reopened.civilizations();
            assert_eq!(reopened_civic.towns()[1], daughter);
            assert_eq!(
                reopened_civic.leader(daughter.id).unwrap().worker_id,
                first.worker_id
            );
            assert_eq!(
                reopened.canonical_bytes().unwrap(),
                w.canonical_bytes().unwrap()
            );
            return;
        }
        assert_eq!(actor.town, first.town_id);
        prev = dest;
    }
    panic!(
        "paid council lease did not produce a daughter: {:?}",
        w.migration_status()
    );
}
