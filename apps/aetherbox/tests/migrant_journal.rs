//! Public-only migration acceptance: real founder population, real stores,
//! paid launch, same worker walking, no daughter town before arrival.
use aetherbox::{
    civilizations::{Culture, EventKind},
    journal::{Command, Journal, Receipt},
    Preset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;

const SIDE: u16 = 32;
const HOME: (u16, u16) = (10, 16);
const SITE: (u16, u16) = (16, 16);
const STOCK_DEADLINE: u64 = 72;

fn edit(j: &mut Journal, w: &mut World, x: u16, y: u16, tool: Tool) {
    assert_eq!(
        j.commit(w, Command::Terrain { x, y, tool }).unwrap(),
        Receipt::Terrain
    );
}

fn prepare_corridor(j: &mut Journal, w: &mut World) {
    // Put the official forestry fixture on a high walkable bench. Changes
    // are ordinary player powers; never assign resident positions or stocks.
    for x in HOME.0..=SITE.0 {
        edit(j, w, x, HOME.1, Tool::Paint(EntropyMaterial::Soil));
        while w.cell(x, HOME.1).unwrap().elevation_cm < 600 {
            edit(j, w, x, HOME.1, Tool::Raise);
        }
        while w.cell(x, HOME.1).unwrap().elevation_cm >= 720 {
            edit(j, w, x, HOME.1, Tool::Lower);
        }
    }
}

fn renew_worksites(j: &mut Journal, w: &mut World) {
    for y in 13u16..=19 {
        for x in 7u16..=13 {
            if x.abs_diff(HOME.0) + y.abs_diff(HOME.1) <= 3 {
                edit(j, w, x, y, Tool::Paint(EntropyMaterial::Timber));
            }
        }
    }
}

fn at_home_candidate(w: &World) -> Option<u32> {
    let civ = w.civilizations();
    let t = civ.towns().first()?;
    if t.residents < 4 || t.hungry_ticks != 0 || t.food < 32 || t.wood < 4 {
        return None;
    }
    let leader = civ.leader(t.id)?;
    civ.workers()
        .iter()
        .filter(|a| a.town == t.id && a.hp >= 70 && (a.x, a.y) == HOME && a.id != leader.worker_id)
        .map(|a| a.id)
        .min()
}

fn prepared() -> (Journal, World, u32) {
    for seed in [2, 3, 4507] {
        let mut w = World::new(seed, Preset::BoxWorld, SIDE).unwrap();
        let mut j = Journal::new(seed, Preset::BoxWorld, SIDE).unwrap();
        prepare_corridor(&mut j, &mut w);
        renew_worksites(&mut j, &mut w);
        if j.commit(
            &mut w,
            Command::Found {
                culture: Culture::Stonekin,
                x: HOME.0,
                y: HOME.1,
            },
        )
        .ok()
            != Some(Receipt::Found(1))
        {
            continue;
        }
        while w.tick() < STOCK_DEADLINE {
            if let Some(worker) = at_home_candidate(&w) {
                let bench_still_dry = (HOME.0..=SITE.0).all(|x| {
                    w.cell(x, HOME.1).is_some_and(|cell| {
                        cell.water_mu <= 32 && cell.ice_mu == 0 && cell.lava_mu == 0
                    })
                });
                if bench_still_dry {
                    assert!(w
                        .civilizations()
                        .events()
                        .any(|e| e.kind == EventKind::Birth));
                    return (j, w, worker);
                }
            }
            if w.tick() % 2 == 0 {
                renew_worksites(&mut j, &mut w);
            }
            j.advance(&mut w).unwrap();
        }
    }
    panic!("no eligible born-and-fed town sent a live nonleader to its center");
}

fn launch(w: &mut World, j: &mut Journal, worker: u32) -> u32 {
    let before = w.canonical_bytes().unwrap();
    let log = j.encode();
    let leader = w.civilizations().leader(1).unwrap().worker_id;
    let command = |worker| Command::LaunchMigrant {
        source: 1,
        worker,
        x: SITE.0,
        y: SITE.1,
    };
    assert!(j.commit(w, command(leader)).is_err());
    assert_eq!(w.canonical_bytes().unwrap(), before);
    assert_eq!(j.encode(), log);

    let stores = w.civilizations().towns()[0];
    let Receipt::MigrantLaunched(id) = j.commit(w, command(worker)).unwrap() else {
        panic!("native charter did not launch");
    };
    let towns = w.civilizations().towns();
    assert_eq!(towns.len(), 1);
    assert_eq!(towns[0].food + 8, stores.food);
    assert_eq!(towns[0].wood + 4, stores.wood);
    assert_eq!(towns[0].stone, stores.stone);
    assert_eq!(towns[0].residents, stores.residents);
    assert!(w.civilizations().neural_snapshot(worker).is_some());
    id
}

#[test]
fn public_paid_migrant_walks_before_original_resident_founds_and_cold_replays() {
    let (mut j, mut w, worker) = prepared();
    launch(&mut w, &mut j, worker);
    let hot = j.encode();
    let (mut cold_j, mut cold) = Journal::reopen(&hot).unwrap();
    assert_eq!(cold_j.encode(), hot);
    assert_eq!(
        cold.canonical_bytes().unwrap(),
        w.canonical_bytes().unwrap()
    );

    let mut prior = HOME;
    let mut moves = 0;
    for _ in 0..20 {
        let had_towns = w.civilizations().towns().len();
        let current_ids: Vec<_> = w.civilizations().workers().iter().map(|a| a.id).collect();
        j.advance(&mut w).unwrap();
        cold_j.advance(&mut cold).unwrap();
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            w.canonical_bytes().unwrap()
        );
        let civ = w.civilizations();
        let current = civ.workers().iter().find(|a| a.id == worker).unwrap();
        let tile = (current.x, current.y);
        let delta = prior.0.abs_diff(tile.0) + prior.1.abs_diff(tile.1);
        assert!(delta <= 1);
        moves += delta;
        if civ.towns().len() == 2 {
            assert_eq!(had_towns, 1);
            assert!(
                moves >= 6,
                "no daughter town may appear before physical travel"
            );
            let daughter = civ.towns()[1];
            assert_eq!((daughter.x, daughter.y), SITE);
            assert_eq!(
                (daughter.culture, daughter.residents),
                (Culture::Stonekin, 1)
            );
            assert_eq!((current.town, tile), (daughter.id, SITE));
            assert_eq!(civ.leader(daughter.id).unwrap().worker_id, worker);
            assert!(civ.neural_snapshot(worker).is_some());
            // Charter won't mint a separate founder, though ordinary life
            // can independently add newborns on this exact simulation tick.
            for a in civ.workers().iter().filter(|a| a.town == daughter.id) {
                assert!(current_ids.contains(&a.id));
            }
            let terminal = j.encode();
            let (_, reopened) = Journal::reopen(&terminal).unwrap();
            assert_eq!(
                reopened.canonical_bytes().unwrap(),
                w.canonical_bytes().unwrap()
            );
            assert_eq!(terminal, cold_j.encode());
            return;
        }
        assert_eq!(current.town, 1);
        prior = tile;
    }
    panic!("paid traveller failed to reach the authored dry bench");
}

#[test]
fn recalled_migrant_waits_for_passable_home_and_refunds_exactly_once() {
    use aetherbox::civilizations::MigrationPhase;

    let (mut j, mut w, worker) = prepared();
    let lease = launch(&mut w, &mut j, worker);
    j.advance(&mut w).unwrap();
    let step = w.migration_status().unwrap();
    let away = step.position.unwrap();
    assert_eq!(step.lease_id, lease);
    assert_eq!(step.worker_id, worker);
    assert_eq!(step.phase, MigrationPhase::Outbound);
    assert_eq!(HOME.0.abs_diff(away.0) + HOME.1.abs_diff(away.1), 1);

    let stores = w.civilizations().towns()[0];
    assert_eq!(
        j.commit(&mut w, Command::RecallMigrant(lease)).unwrap(),
        Receipt::MigrantRecallRequested(lease)
    );
    assert_eq!(
        w.migration_status().unwrap().phase,
        MigrationPhase::RecallRequested
    );
    assert_eq!(w.civilizations().towns()[0], stores);
    let requested = j.encode();
    assert!(j.commit(&mut w, Command::RecallMigrant(lease)).is_err());
    assert_eq!(j.encode(), requested);

    // A reversible three-step drop exceeds the actual 145 cm path slope
    // limit even at the authored corridor's worst allowed initial slope.
    let grade = w.cell(HOME.0, HOME.1).unwrap().elevation_cm;
    for _ in 0..3 {
        edit(&mut j, &mut w, HOME.0, HOME.1, Tool::Lower);
    }
    let lip = w.cell(away.0, away.1).unwrap().elevation_cm;
    assert!(w.cell(HOME.0, HOME.1).unwrap().elevation_cm.abs_diff(lip) > 145);
    j.advance(&mut w).unwrap();
    assert_eq!(
        w.migration_status().unwrap().phase,
        MigrationPhase::Returning
    );
    j.advance(&mut w).unwrap();
    assert_eq!(w.migration_status().unwrap().phase, MigrationPhase::Held);
    assert_eq!(w.migration_status().unwrap().position, Some(away));
    assert_eq!(w.civilizations().towns().len(), 1);

    // Leave room for the return edge, settlement/refund and one extra tick
    // without crossing scheduled civic feeding/birth/industry (multiples of 8).
    while w.tick() % 8 > 4 {
        j.advance(&mut w).unwrap();
        let held = w.migration_status().unwrap();
        assert_eq!(
            (held.phase, held.position),
            (MigrationPhase::Held, Some(away))
        );
    }
    let held_bytes = j.encode();
    let (mut cold_j, mut cold) = Journal::reopen(&held_bytes).unwrap();
    assert_eq!(cold.migration_status(), w.migration_status());
    assert_eq!(
        cold.canonical_bytes().unwrap(),
        w.canonical_bytes().unwrap()
    );
    for _ in 0..3 {
        edit(&mut j, &mut w, HOME.0, HOME.1, Tool::Raise);
        edit(&mut cold_j, &mut cold, HOME.0, HOME.1, Tool::Raise);
    }
    assert_eq!(w.cell(HOME.0, HOME.1).unwrap().elevation_cm, grade);
    j.advance(&mut w).unwrap();
    cold_j.advance(&mut cold).unwrap();
    let back = w.migration_status().unwrap();
    assert_eq!(
        (back.phase, back.position),
        (MigrationPhase::Returning, Some(HOME))
    );

    // Isolate the treasury delta without injecting resources or changing job
    // selectors. Stone at each real citizen's work tile can yield stone, but
    // no Forage or Fell stock; no crop plot, trade partner or workshop exists.
    fn close_food_wood_jobs(j: &mut Journal, w: &mut World) {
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
    close_food_wood_jobs(&mut j, &mut w);
    close_food_wood_jobs(&mut cold_j, &mut cold);
    let before = w.civilizations().towns()[0];
    j.advance(&mut w).unwrap();
    cold_j.advance(&mut cold).unwrap();
    assert!(w.migration_status().is_none());
    assert_eq!(w.civilizations().towns().len(), 1);
    let after = w.civilizations().towns()[0];
    assert_eq!((after.food, after.wood), (before.food + 8, before.wood + 4));
    assert_eq!(after.residents, before.residents);
    assert!(w
        .civilizations()
        .workers()
        .iter()
        .any(|a| a.id == worker && a.town == 1));
    assert!(j.commit(&mut w, Command::RecallMigrant(lease)).is_err());
    close_food_wood_jobs(&mut j, &mut w);
    close_food_wood_jobs(&mut cold_j, &mut cold);
    j.advance(&mut w).unwrap();
    cold_j.advance(&mut cold).unwrap();
    let next = w.civilizations().towns()[0];
    assert_eq!((next.food, next.wood), (after.food, after.wood));
    assert_eq!(cold_j.encode(), j.encode());
    assert_eq!(
        cold.canonical_bytes().unwrap(),
        w.canonical_bytes().unwrap()
    );
}
