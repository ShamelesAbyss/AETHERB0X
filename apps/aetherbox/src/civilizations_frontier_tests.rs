// SPDX-License-Identifier: Apache-2.0
use super::*;
use crate::Ruleset;
use std::cell::RefCell;

#[test]
fn founding_halls_house_five_real_registered_people_and_replay_growth() {
    use crate::{
        journal::{Command, Journal, Receipt},
        Preset, World,
    };
    let mut w = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
    let mut j = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
    // Four legal sites on this seed, committed exactly as player commands.
    for (culture, x, y) in [
        (Culture::Verdant, 31, 33),
        (Culture::Stonekin, 34, 29),
        (Culture::Emberborn, 28, 29),
        (Culture::Dawnfolk, 33, 23),
    ] {
        assert!(matches!(
            j.commit(&mut w, Command::Found { culture, x, y }),
            Ok(Receipt::Found(_))
        ));
    }
    let c = w.civilizations();
    let people = w.families().unwrap();
    assert_eq!((c.workers().len(), people.len()), (20, 20));
    for t in c.towns() {
        assert_eq!(c.occupancy(t.id, 0), Some((5, 5)));
        assert_eq!((t.food, t.wood, t.stone), (18, 4, 4));
        assert_eq!((c.housing_capacity(t.id), c.population(t.id)), (5, 5));
        let mut ids = BTreeSet::new();
        for p in people.iter().filter(|p| p.origin == t.id) {
            assert_eq!(p.home, Some(t.id));
            assert!(!p.born && p.guardian.is_none() && ids.insert(p.id));
            assert!(c.workers().iter().any(|a| a.id == p.id && a.town == t.id));
        }
        assert_eq!(ids.len(), 5);
    }
    for tick in 1..=64 {
        let count = w.civilizations().towns().len();
        let previous: BTreeMap<_, _> = w
            .civilizations()
            .workers()
            .iter()
            .map(|w| (w.id, w.town))
            .collect();
        j.advance(&mut w).unwrap();
        let c = w.civilizations();
        for t in &c.towns()[count..] {
            let mut incoming = c.workers().iter().filter(|w| w.town == t.id);
            let id = incoming.next().unwrap().id;
            assert!(incoming.next().is_none());
            assert!(previous[&id] < t.id);
            assert_eq!(c.occupancy(t.id, 0), Some((1, 4)));
            assert_eq!(c.address(id).unwrap().moved_in, tick);
        }
        verify_beds(c);
    }
    assert!(w.civilizations().towns().len() > 4);
    let people = w.families().unwrap();
    assert_eq!(people.iter().filter(|p| !p.born).count(), 20);
    for p in people {
        let address = w.civilizations().address(p.id);
        assert_eq!(address.map(|a| a.town), p.home);
        if let Some(a) = address {
            assert_eq!((a.entered, a.born), (p.entered, p.born));
        }
    }
    assert!(w.civilizations().workers().len() > 20);
    assert!(w.civilizations().buildings().len() > 4);
    let (journal, replay) = Journal::reopen(&j.encode()).unwrap();
    assert_eq!(journal.encode(), j.encode());
    assert_eq!(
        replay.civilizations().state_hash(),
        w.civilizations().state_hash()
    );
    assert_eq!(replay.families(), w.families());
    assert!(replay.canonical_bytes().unwrap() == w.canonical_bytes().unwrap());

    let mut legacy = Civilizations::new_with_ruleset(9181, 64, Ruleset::V020);
    assert_eq!(legacy.found(Culture::Dawnfolk, 12, 12, valley), Some(1));
    assert_eq!((legacy.population(1), legacy.housing_capacity(1)), (3, 4));
}

fn verify_beds(c: &Civilizations) {
    let mut occupied = BTreeMap::new();
    let mut incoming = vec![[0u16; 3]; c.towns().len()];
    for w in c.workers() {
        if let Some(task) = c.task(w.id).filter(|t| t.units > 0) {
            assert_eq!(task.role, CivicRole::Deliver);
            incoming[w.town as usize - 1][task.job as usize] += task.units;
        }
        let home = c.address(w.id).unwrap();
        assert_eq!(home.town, w.town);
        *occupied.entry((w.town, home.ordinal)).or_insert(0u8) += 1;
        if let Some(a) = c.task(w.id).filter(|a| a.role == CivicRole::Rest) {
            // A delivery just completed at a shared store may end away
            // from the worker's own house. Its next rest order heads home.
            assert!(c.frontier.as_ref().unwrap().claimed.contains(&a.target));
        }
    }
    for b in c.buildings() {
        let used = occupied.remove(&(b.town, b.ordinal)).unwrap_or_default();
        if b.stage.is_some() {
            assert_eq!(used, 0);
            assert_eq!(c.occupancy(b.town, b.ordinal), None);
        } else {
            let (residents, beds) = c.occupancy(b.town, b.ordinal).unwrap();
            assert_eq!(used, residents);
            assert!(residents <= beds);
        }
    }
    assert!(occupied.is_empty());
    for (d, loads) in c.frontier.as_ref().unwrap().districts.iter().zip(incoming) {
        assert_eq!(loads, d.incoming);
    }
}

fn valley(x: u16, y: u16) -> Option<EntropyCell> {
    Some(EntropyCell {
        material: match (x + 3 * y) % 7 {
            0 => EntropyMaterial::Stone,
            1 => EntropyMaterial::Timber,
            _ => EntropyMaterial::Soil,
        },
        vegetation_mu: 420,
        soil_moisture_mu: 180,
        durability: 1000,
        fuel_mu: 780,
        ..Default::default()
    })
}

#[test]
fn a_dry_higher_bank_is_workable_but_flooding_and_fire_still_warn() {
    let shore = |x, y| {
        let mut c = valley(x, y)?;
        c.elevation_cm = 40;
        if (x, y) == (13, 12) {
            c.elevation_cm = 35;
            c.water_mu = 50;
        }
        Some(c)
    };
    let incident = |frontier, p| incident_near(p, 32, Ruleset::V020, frontier, &shore);
    assert_eq!(incident(true, (12, 12)), None);
    let flood = Some((EnvironmentalIncident::Flood, (13, 12)));
    assert_eq!(incident(false, (12, 12)), flood);
    assert_eq!(incident(true, (13, 12)), flood);
    let hazard = |burning| {
        incident_near((12, 12), 32, Ruleset::V020, true, &|x, y| {
            let mut c = shore(x, y)?;
            if c.water_mu > 0 {
                c.elevation_cm = 41;
                c.burning = burning;
            }
            Some(c)
        })
    };
    assert_eq!(hazard(false), flood);
    assert_eq!(hazard(true), Some((EnvironmentalIncident::Fire, (13, 12))));
}

/// Exercise the same finite ground debits as the World harvest adapter.
fn settle(side: u16, count: u16, through: u64) -> Civilizations {
    let mut c = Civilizations::new_with_frontier(9181, side, Ruleset::V020, true);
    let cells = RefCell::new(
        (0..side)
            .flat_map(|y| (0..side).map(move |x| valley(x, y).unwrap()))
            .collect::<Vec<_>>(),
    );
    let at = |x: u16, y: u16| y as usize * side as usize + x as usize;
    let terrain = |x, y| Some(cells.borrow()[at(x, y)]);
    for row in 0..count {
        for col in 0..count {
            let (x, y) = (6 + 12 * col, 6 + 12 * row);
            assert!(c.found(Culture::Dawnfolk, x, y, terrain).is_some());
        }
    }
    let mut spent = 0;
    for tick in 1..=through {
        c.step_measured(
            tick,
            terrain,
            |_| crate::industry::Equipment::default(),
            |x, y, job, want| {
                let mut data = cells.borrow_mut();
                let ground = &mut data[at(x, y)];
                let (stock, price) = match job {
                    Job::Forage => (&mut ground.vegetation_mu, 5),
                    Job::Fell if ground.material == EntropyMaterial::Timber => {
                        (&mut ground.fuel_mu, 12)
                    }
                    Job::Fell => (&mut ground.vegetation_mu, 18),
                    Job::Quarry => (&mut ground.durability, 20),
                    _ => return 0,
                };
                let delivered = want.min(*stock / price);
                *stock -= delivered * price;
                spent += u64::from(delivered);
                delivered
            },
        );
    }
    println!("tick {through}, towns {}, workers {}, homes {}, fields {}, lanes {}, gathered {spent}, digest {:016x}",c.towns.len(),c.workers.len(),c.buildings().len(),c.fields().len(),c.lanes().len(),c.state_hash());
    assert!(spent > 0);
    for job in [Job::Forage, Job::Fell, Job::Quarry] {
        let counts = c.freight(job).unwrap();
        let carrying: u64 = c
            .workers
            .iter()
            .filter_map(|w| c.task(w.id))
            .filter(|a| a.job == job && a.role == CivicRole::Deliver)
            .map(|a| u64::from(a.units))
            .sum();
        assert!(counts.delivered > 0, "{job:?}");
        assert_eq!(counts.collected, counts.delivered + counts.lost + carrying);
    }
    c
}

#[test]
fn growth_is_paid_reachable_spatial_and_replayable() {
    let a = settle(32, 2, 240);
    let b = settle(32, 2, 240);
    assert_eq!(a.state_hash(), b.state_hash());
    assert_eq!(a.workers(), b.workers());
    assert_eq!(a.buildings(), b.buildings());
    assert_eq!(a.fields(), b.fields());
    assert_eq!(a.lanes(), b.lanes());
    assert!(a.towns().iter().all(|t| a.house_count(t.id) > 4));
    let mut sites = BTreeSet::new();
    for b in a.buildings() {
        assert!(sites.insert((b.x, b.y)));
        if b.kind == CivicBuildingKind::House {
            let t = a.towns[b.town as usize - 1];
            assert!(b.x.abs_diff(t.x) % 4 != 0 && b.y.abs_diff(t.y) % 4 != 0);
        }
    }
    assert!(a.fields().iter().any(|f| f.last_harvest != 0));
    for f in a.fields() {
        assert!(sites.insert((f.x, f.y)));
    }
    assert!(a.lanes().iter().any(|l| l.passes >= 2));
    assert!(a.lanes().iter().all(|l| distance(l.from, l.to) == 1));
}

#[test]
fn thousands_of_individual_workers_grow_from_live_towns() {
    let c = settle(128, 10, 224);
    assert_eq!(c.towns.len(), 100);
    assert!(c.workers.len() > 2_000);
    assert_eq!(c.cortex.live_agents(), c.workers.len());
    verify_beds(&c);
    let bytes = c.freeze_frontier().unwrap();
    let restored = Civilizations::thaw_frontier(&bytes).unwrap();
    verify_beds(&restored);
    assert_eq!(restored.state_hash(), c.state_hash());
    assert_eq!(restored.flight.total_recorded(), 224);
    assert!(restored.freeze_frontier().unwrap() == bytes);
    let mut tally = vec![0; c.towns.len()];
    for w in &c.workers {
        tally[w.town as usize - 1] += 1;
    }
    for t in &c.towns {
        assert_eq!(c.population(t.id), tally[t.id as usize - 1]);
        assert!(c.population(t.id) <= c.housing_capacity(t.id));
    }
    assert!(c.workers.windows(2).all(|p| p[0].id < p[1].id));
}

#[test]
fn a_void_around_a_town_never_becomes_free_housing() {
    let mut c = Civilizations::new_with_frontier(17, 32, Ruleset::V020, true);
    let island = |x, y| {
        if (x, y) == (16, 16) {
            valley(x, y)
        } else {
            None
        }
    };
    c.found(Culture::Dawnfolk, 16, 16, island).unwrap();
    c.towns[0].wood = 80;
    c.towns[0].stone = 80;
    for tick in 1..=16 {
        c.step(tick, island);
    }
    assert_eq!(c.house_count(1), 1);
    assert_eq!(c.towns[0].wood, 80);
    assert_eq!(c.towns[0].stone, 80);
    assert!(c.construction(1).is_none() && c.fields().is_empty());
}

#[test]
fn an_isolated_hall_without_food_really_loses_its_people() {
    let mut c = Civilizations::new_with_frontier(7, 32, Ruleset::V020, true);
    let barren = |_, _| {
        Some(EntropyCell {
            material: EntropyMaterial::Sand,
            ..Default::default()
        })
    };
    c.found(Culture::Verdant, 16, 16, barren).unwrap();
    for tick in 1..=40 {
        c.step(tick, barren);
    }
    assert_eq!((c.towns[0].food, c.towns[0].hungry_ticks), (0, 16));
    assert!(c.workers.iter().all(|w| w.hp < 100));
    for tick in 41..=112 {
        c.step(tick, barren);
    }
    assert!(c.workers.is_empty() && c.fields().is_empty());
    assert_eq!(c.population(1), 0);
    assert_eq!(c.freight(Job::Forage).unwrap(), CivicFreight::default());
}

#[test]
fn returning_workers_can_round_a_wall_or_wait_for_a_crossing() {
    let mut c = Civilizations::new_with_frontier(17, 32, Ruleset::V020, true);
    c.found(Culture::Dawnfolk, 16, 16, valley).unwrap();
    let wall = |x, y| {
        if x == 15 && (14..=18).contains(&y) {
            None
        } else {
            valley(x, y)
        }
    };
    let mut walking = Walking::default();
    let mut at = (14, 16);
    let mut seen = BTreeSet::from([at]);
    let goal = (16, 16);
    for _ in 0..8 {
        let next = walking.move_to(32, c.towns[0], at, goal, &wall).unwrap();
        assert_eq!(distance(next, at), 1);
        assert!(seen.insert(next));
        at = next;
    }
    assert_eq!(at, goal);
    let blocked = |x, y| if x == 15 { None } else { valley(x, y) };
    assert!(walking.move_to(32, c.towns[0], (14, 16), goal, &blocked).is_none());
}

#[test]
fn a_harvest_has_one_owner_until_physical_delivery_or_loss() {
    use std::cell::Cell;
    for death in [false, true] {
        let mut c = Civilizations::new_with_frontier(17, 32, Ruleset::V020, true);
        let stock = Cell::new(15u16);
        let ground = |x, y| {
            Some(EntropyCell {
                material: EntropyMaterial::Soil,
                vegetation_mu: if (x, y) == (18, 16) { stock.get() } else { 0 },
                ..Default::default()
            })
        };
        c.found(Culture::Verdant, 16, 16, ground).unwrap();
        let gather = |x, y, job, want: u16| {
            assert_eq!((x, y, job), (18, 16, Job::Forage));
            let debit = want.min(stock.get() / 5);
            stock.set(stock.get() - 5 * debit);
            debit
        };
        for tick in 1..=3 {
            c.step_measured(tick, ground, |_| Default::default(), gather);
        }
        assert_eq!(stock.get(), 0);
        assert_eq!(c.frontier.as_ref().unwrap().incoming(1, Job::Forage), 3);
        assert_eq!(c.towns[0].food, 18);
        let carrier = c.workers.iter().position(|w| c.is_hauling(w.id)).unwrap();
        let worker = c.workers[carrier];
        assert_eq!((worker.x, worker.y), (18, 16));
        assert_eq!(
            c.task(worker.id),
            Some(CivicTask {
                role: CivicRole::Deliver,
                job: Job::Forage,
                target: (16, 16),
                units: 3
            })
        );
        let digest = c.state_hash();
        c.frontier
            .as_mut()
            .unwrap()
            .tasks
            .get_mut(&worker.id)
            .unwrap()
            .units = 2;
        assert_ne!(digest, c.state_hash());
        c.frontier
            .as_mut()
            .unwrap()
            .tasks
            .get_mut(&worker.id)
            .unwrap()
            .units = 3;
        if death {
            c.workers[carrier].hp = 0;
        }
        c.step_measured(4, ground, |_| Default::default(), gather);
        assert_eq!(c.towns[0].food, 18);
        if !death {
            assert_eq!((c.workers[carrier].x, c.workers[carrier].y), (17, 16));
            assert!(c.is_hauling(worker.id));
        }
        c.step_measured(5, ground, |_| Default::default(), gather);
        assert_eq!(c.frontier.as_ref().unwrap().incoming(1, Job::Forage), 0);
        assert!(!c.is_hauling(worker.id));
        assert_eq!(c.towns[0].food, if death { 18 } else { 21 });
        assert_eq!(
            c.freight(Job::Forage),
            Some(CivicFreight {
                collected: 3,
                delivered: if death { 0 } else { 3 },
                lost: if death { 3 } else { 0 }
            })
        );
        c.step_measured(6, ground, |_| Default::default(), gather);
        assert_eq!(c.towns[0].food, if death { 18 } else { 21 });
    }
}

#[test]
fn one_tree_supplies_a_real_building_or_is_lost_with_its_builder() {
    use std::cell::Cell;
    for death in [false, true] {
        let mut c = Civilizations::new_with_frontier(17, 32, Ruleset::V020, true);
        // Four starter timbers plus a finite tree pay the all-wood recipe.
        let fuel = Cell::new(24u16 * 12);
        let land = |x, y| {
            let tree = (x, y) == (18, 16);
            Some(EntropyCell {
                material: if tree {
                    EntropyMaterial::Timber
                } else {
                    EntropyMaterial::Sand
                },
                fuel_mu: if tree { fuel.get() } else { 0 },
                ..Default::default()
            })
        };
        c.found(Culture::Verdant, 16, 16, land).unwrap();
        c.towns[0].food = 36;
        let gather = |x, y, job, want: u16| {
            assert_eq!((x, y, job), (18, 16, Job::Fell));
            let debit = want.min(fuel.get() / 12);
            fuel.set(fuel.get() - debit * 12);
            debit
        };
        let step = |c: &mut Civilizations, tick| {
            c.step_measured(tick, land, |_| Default::default(), gather)
        };
        for tick in 1..=8 {
            step(&mut c, tick);
        }
        assert_eq!(fuel.get(), 0);
        assert_eq!(c.freight(Job::Fell).unwrap().delivered, 24);
        assert_eq!(c.towns[0].wood, 0);
        assert_eq!(
            c.build_supply(1),
            Some(CivicSupply::Reserved { store: (16, 16) })
        );
        let site = c.buildings()[1];
        assert_eq!(c.housing_capacity(1), 5);
        step(&mut c, 9);
        let Some(CivicSupply::Carried { worker }) = c.build_supply(1) else {
            panic!("builder did not collect")
        };
        assert!(c.is_hauling(worker));
        assert_eq!(c.build_load(worker), Some((28, 0)));
        assert_eq!(c.task(worker).unwrap().target, (site.x, site.y));
        let idx = c.workers.iter().position(|a| a.id == worker).unwrap();
        assert_eq!((c.workers[idx].x, c.workers[idx].y), (16, 16));
        step(&mut c, 10);
        assert_eq!(
            distance((c.workers[idx].x, c.workers[idx].y), (site.x, site.y)),
            1
        );
        assert_eq!(c.construction(1).unwrap().progress, 0);
        if death {
            c.workers[idx].hp = 0;
        }
        step(&mut c, 11);
        assert!(!c.is_hauling(worker));
        if death {
            assert_eq!(c.build_supply(1), Some(CivicSupply::Lost));
        } else {
            assert_eq!(c.build_supply(1), Some(CivicSupply::OnSite));
            assert_eq!(c.buildings()[1].stage, Some(BuildStage::Framing));
        }
        for tick in 12..=16 {
            step(&mut c, tick);
        }
        assert_eq!(c.towns[0].wood, 0);
        if death {
            assert_eq!(c.housing_capacity(1), 5);
            assert_eq!(c.buildings()[1].stage, Some(BuildStage::Foundation));
        } else {
            assert_eq!(c.housing_capacity(1), 9);
            assert_eq!(c.build_supply(1), None);
            assert_eq!(c.buildings()[1].stage, None);
            let newborn = c.workers.last().unwrap();
            assert_eq!(c.population(1), 6);
            assert_eq!((newborn.x, newborn.y), (site.x, site.y));
        }
    }
}
