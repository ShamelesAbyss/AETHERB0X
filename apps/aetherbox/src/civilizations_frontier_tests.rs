// SPDX-License-Identifier: Apache-2.0
use super::*;
use crate::Ruleset;
use std::cell::RefCell;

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
    let mut tally = vec![0; c.towns.len()];
    for w in &c.workers {
        tally[w.town as usize - 1] += 1;
    }
    for t in &c.towns {
        assert_eq!(c.population(t.id), tally[t.id as usize - 1]);
        assert!(c.population(t.id) <= c.house_count(t.id) * 4);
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
