// Shared test-only setup: ordinary ABJ commands, native births and actual work.
use super::{Command, Culture, EventKind, Journal, Preset, Receipt, Tool, World};
use eidolith::entropy::EntropyMaterial;

const SIDE: u16 = 32;
pub(super) const HOME: (u16, u16) = (10, 16);
pub(super) const SITE: (u16, u16) = (16, 16);
const STOCK_DEADLINE: u64 = 72;

pub(super) fn edit(j: &mut Journal, w: &mut World, x: u16, y: u16, tool: Tool) {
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

pub(super) fn prepared() -> (Journal, World, u32) {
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
