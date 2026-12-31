//! The council obtains no new resident or treasury authority. A native town
//! qualifies by actually growing and working, and the existing migrant walks.
use aetherbox::{
    civilizations::{Culture, EventKind, MIGRATION_FOOD, MIGRATION_WOOD},
    journal::{Command, Journal, Receipt},
    Preset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;

#[path = "support/migrant_tools.rs"]
mod fixture;
use fixture::{edit, HOME, SITE};

fn renew(j: &mut Journal, w: &mut World, pattern: u16) {
    // Three deterministic husbandry rhythms applied to both branches.
    // Alter resources through actual terrain actions, never residents/IDs.
    for y in 13u16..=19 {
        for x in 7u16..=13 {
            if x.abs_diff(HOME.0) + y.abs_diff(HOME.1) <= 3 {
                let m = if pattern == 2 && (x + y) % 3 == 0 {
                    EntropyMaterial::Soil
                } else {
                    EntropyMaterial::Timber
                };
                edit(j, w, x, y, Tool::Paint(m));
            }
        }
    }
}

// The birth stage precedes council and follows the older citizens' movement.
fn late_founder(seed: u64, founding_tick: u64, pattern: u16) -> (Journal, World) {
    let mut j = Journal::new(seed, Preset::BoxWorld, 32).unwrap();
    let mut w = World::new(seed, Preset::BoxWorld, 32).unwrap();
    while w.tick() < founding_tick {
        j.advance(&mut w).unwrap();
    }
    for x in HOME.0..=SITE.0 {
        edit(
            &mut j,
            &mut w,
            x,
            HOME.1,
            Tool::Paint(EntropyMaterial::Soil),
        );
        while w.cell(x, HOME.1).unwrap().elevation_cm < 600 {
            edit(&mut j, &mut w, x, HOME.1, Tool::Raise);
        }
        while w.cell(x, HOME.1).unwrap().elevation_cm >= 720 {
            edit(&mut j, &mut w, x, HOME.1, Tool::Lower);
        }
    }
    renew(&mut j, &mut w, pattern);
    assert_eq!(
        j.commit(
            &mut w,
            Command::Found {
                culture: Culture::Stonekin,
                x: HOME.0,
                y: HOME.1
            }
        )
        .unwrap(),
        Receipt::Found(1)
    );
    assert_eq!(w.civilizations().towns()[0].residents, 3);
    (j, w)
}

fn assert_no_manual_launch(bytes: &[u8]) {
    // Fixture uses no ETH1 imports and therefore only fixed-size ABJ records.
    // Look at opcodes, not raw byte occurrence inside coordinates/checksum.
    const HEADER: usize = 28;
    const RECORD: usize = 32;
    const CHECKSUM: usize = 4;
    assert_eq!(&bytes[..4], b"ABJ6");
    let count = u32::from_le_bytes(bytes[24..28].try_into().unwrap()) as usize;
    assert_eq!(bytes.len(), HEADER + count * RECORD + CHECKSUM);
    assert!(bytes[HEADER..bytes.len() - CHECKSUM]
        .chunks_exact(RECORD)
        .all(|entry| entry[8] != 47)); // LaunchMigrant: explicit charter only
}

#[test]
fn opt_in_council_funds_one_native_migrant_then_replays_exactly() {
    let mut diagnostics = Vec::new();
    let mut launched = None;
    for (seed, founding_tick, pattern) in [
        (2, 24, 0),
        (2, 25, 0),
        (2, 26, 0),
        (2, 24, 1),
        (2, 25, 2),
        (3, 24, 0),
        (3, 25, 1),
        (4507, 24, 0),
        (4507, 26, 2),
    ] {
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
            let terminal = j.encode();
            assert_no_manual_launch(&terminal);
            assert_eq!(cold_j.encode(), terminal);
            let (_, reopened) = Journal::reopen(&terminal).unwrap();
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
