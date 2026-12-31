//! Off-center council resident: no synthetic birth, relocation or pantry set.
use aetherbox::{
    civilizations::{Culture, EventKind, MIGRATION_FOOD, MIGRATION_WOOD},
    journal::{Command, Journal, Receipt},
    Preset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;

#[path = "support/migrant_fixture.rs"]
mod fixture;
use fixture::{edit, prepared, HOME};

const COUNCIL: u64 = 32;

fn dist(a: (u16, u16), b: (u16, u16)) -> u16 {
    a.0.abs_diff(b.0) + a.1.abs_diff(b.1)
}

// Existing canonical trailer when nomination is pending; intentionally no new
// public production accessor. Fixed-size tail, not a loose substring match.
fn pending(w: &World) -> Option<(u32, u32, u64)> {
    let bytes = w.canonical_bytes().unwrap();
    let tail = bytes.get(bytes.len().checked_sub(20)?..)?;
    if &tail[..4] != b"CRDV" {
        return None;
    }
    Some((
        u32::from_le_bytes(tail[4..8].try_into().unwrap()),
        u32::from_le_bytes(tail[8..12].try_into().unwrap()),
        u64::from_le_bytes(tail[12..20].try_into().unwrap()),
    ))
}

fn land_work(j: &mut Journal, w: &mut World, rhythm: u16) {
    for y in 13u16..=19 {
        for x in 7u16..=13 {
            if dist((x, y), HOME) <= 3 && (x, y) != HOME {
                let kind = if rhythm == 2 && (x + y) % 3 == 0 {
                    EntropyMaterial::Soil
                } else {
                    EntropyMaterial::Timber
                };
                edit(j, w, x, y, Tool::Paint(kind));
            }
        }
    }
}

fn grade_home_paths(j: &mut Journal, w: &mut World) {
    // Real player-built slope correction around the high home bench. The
    // original fixture raises the bench, not its neighboring working plots.
    for y in 13u16..=19 {
        for x in 7u16..=13 {
            if dist((x, y), HOME) > 3 {
                continue;
            }
            while w.cell(x, y).unwrap().elevation_cm < 600 {
                edit(j, w, x, y, Tool::Raise);
            }
            while w.cell(x, y).unwrap().elevation_cm >= 720 {
                edit(j, w, x, y, Tool::Lower);
            }
        }
    }
}

fn close_current_food_wood_work(j: &mut Journal, w: &mut World) {
    // Temporary native materials to isolate treasury debits from unrelated
    // production. Stone can be quarried, but cannot be Foraged or Felled.
    let tiles: std::collections::BTreeSet<_> = w
        .civilizations()
        .workers()
        .iter()
        .map(|a| (a.x, a.y))
        .collect();
    for (x, y) in tiles {
        edit(j, w, x, y, Tool::Paint(EntropyMaterial::Stone));
    }
}

fn tile(w: &World, worker: u32) -> (u16, u16) {
    let actor = w
        .civilizations()
        .workers()
        .iter()
        .find(|a| a.id == worker)
        .unwrap();
    (actor.x, actor.y)
}

#[test]
fn established_council_resident_walks_home_unpaid_before_native_charter() {
    let (baseline, _, _) = prepared();
    let snapshot = baseline.encode();
    let mut nominee = None;
    let mut diagnostics = Vec::new();
    for (rhythm, grade) in [(0, false), (0, true), (1, true), (2, true)] {
        let (mut j, mut w) = Journal::reopen(&snapshot).unwrap();
        let (mut off_j, mut off) = Journal::reopen(&snapshot).unwrap();
        assert_eq!(
            j.commit(&mut w, Command::SetCivicExpansion(true)).unwrap(),
            Receipt::CivicExpansionSet(true)
        );
        while w.tick() < COUNCIL {
            if grade && w.tick() + 1 == COUNCIL {
                grade_home_paths(&mut j, &mut w);
                grade_home_paths(&mut off_j, &mut off);
            }
            if w.tick() % (2 + u64::from(rhythm)) == 0 {
                land_work(&mut j, &mut w, rhythm);
                land_work(&mut off_j, &mut off, rhythm);
            }
            j.advance(&mut w).unwrap();
            off_j.advance(&mut off).unwrap();
        }
        let sponsor = w.civilizations().towns()[0];
        let leader = w.civilizations().leader(1).unwrap().worker_id;
        let center_eligibles = w
            .civilizations()
            .workers()
            .iter()
            .filter(|a| a.town == 1 && a.hp >= 70 && a.id != leader && (a.x, a.y) == HOME)
            .count();
        diagnostics.push((
            rhythm,
            grade,
            sponsor.residents,
            sponsor.food,
            sponsor.wood,
            center_eligibles,
        ));
        if center_eligibles != 0 || w.migration_status().is_some() {
            continue;
        }
        let Some((source, worker, deadline)) = pending(&w) else {
            continue;
        };
        assert_eq!((source, deadline), (1, COUNCIL + 6));
        assert_ne!(worker, leader);
        assert_ne!(tile(&w, worker), HOME);
        assert_eq!(sponsor, off.civilizations().towns()[0]);
        assert_eq!(w.civilizations().workers(), off.civilizations().workers());
        assert_eq!(pending(&off), None);
        nominee = Some((j, w, off_j, off, worker, deadline, rhythm));
        break;
    }
    let Some((mut j, mut w, mut off_j, mut off, worker, deadline, rhythm)) = nominee else {
        panic!("no actual off-center council ticket (rhythm/grade/residents/food/wood/center): {diagnostics:?}");
    };

    let (mut replay_j, mut replay) = Journal::reopen(&j.encode()).unwrap();
    assert_eq!(pending(&replay), pending(&w));
    assert_eq!(
        replay.canonical_bytes().unwrap(),
        w.canonical_bytes().unwrap()
    );

    let mut past = tile(&w, worker);
    let mut approached = 0;
    let mut launched = None;
    while w.tick() < deadline {
        close_current_food_wood_work(&mut j, &mut w);
        close_current_food_wood_work(&mut replay_j, &mut replay);
        close_current_food_wood_work(&mut off_j, &mut off);
        j.advance(&mut w).unwrap();
        replay_j.advance(&mut replay).unwrap();
        off_j.advance(&mut off).unwrap();
        assert_eq!(
            replay.canonical_bytes().unwrap(),
            w.canonical_bytes().unwrap()
        );
        let pos = tile(&w, worker);
        assert_eq!(
            dist(past, pos),
            1,
            "the unpaid journey takes one native edge"
        );
        approached += 1;
        past = pos;
        let on = w.civilizations().towns()[0];
        let control = off.civilizations().towns()[0];
        assert!(off.migration_status().is_none());
        assert_eq!(w.civilizations().towns().len(), 1);
        if let Some(status) = w.migration_status() {
            assert_eq!(status.worker_id, worker);
            assert_eq!(status.position, Some(HOME));
            assert_eq!(pending(&w), None);
            assert_eq!(on.food + MIGRATION_FOOD, control.food);
            assert_eq!(on.wood + MIGRATION_WOOD, control.wood);
            launched = Some(status);
            break;
        }
        assert_eq!((on.food, on.wood), (control.food, control.wood));
        assert_eq!(pending(&w), Some((1, worker, deadline)));
        let (_, moved_replay) = Journal::reopen(&j.encode()).unwrap();
        assert_eq!(tile(&moved_replay, worker), pos);
    }
    assert!(approached > 0);
    let launch =
        launched.expect("unpaid actual resident reached origin but no paid route followed");

    let mut traveled = 0;
    let mut past = HOME;
    for _ in 0..20 {
        if w.tick() % 2 == 0 {
            land_work(&mut j, &mut w, rhythm);
            land_work(&mut replay_j, &mut replay, rhythm);
        }
        j.advance(&mut w).unwrap();
        replay_j.advance(&mut replay).unwrap();
        assert_eq!(
            replay.canonical_bytes().unwrap(),
            w.canonical_bytes().unwrap()
        );
        let pos = tile(&w, worker);
        let hop = dist(past, pos);
        assert!(hop <= 1);
        traveled += hop;
        past = pos;
        if w.civilizations().towns().len() == 2 {
            assert!(traveled >= dist(HOME, launch.destination));
            let daughter = w.civilizations().towns()[1];
            assert_eq!(
                (daughter.x, daughter.y, daughter.culture, daughter.residents),
                (
                    launch.destination.0,
                    launch.destination.1,
                    Culture::Stonekin,
                    1
                )
            );
            assert_eq!(
                w.civilizations().leader(daughter.id).unwrap().worker_id,
                worker
            );
            let (_, terminal) = Journal::reopen(&j.encode()).unwrap();
            assert_eq!(
                terminal.canonical_bytes().unwrap(),
                w.canonical_bytes().unwrap()
            );
            return;
        }
    }
    panic!(
        "native charter did not reach daughter settlement: {:?}",
        w.migration_status()
    );
}
