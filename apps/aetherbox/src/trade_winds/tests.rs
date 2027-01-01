// SPDX-License-Identifier: Apache-2.0
use super::*;
use crate::{
    civilizations::{Culture, Decree},
    journal::{Command, Journal, Receipt},
    Preset,
};

fn contact(tick: u64, from: u32, to: u32) -> Delivery {
    Delivery {
        tick,
        from,
        to,
        goods: Exchange::AlliedFood { rations: 2 },
    }
}

fn snapshot(since: u64, towns: &[u32], rows: Vec<Delivery>) -> TradeWinds {
    let coverage = [
        Ledger::Civic,
        Ledger::Caravans,
        Ledger::Accords,
        Ledger::Voyages,
    ]
    .map(|ledger| LogSpan {
        ledger,
        oldest_tick: None,
        records: 0,
    });
    network(since, 96, coverage, towns.iter().copied(), rows)
}

#[test]
fn contacts_aggregate_without_linking_unrelated_islands_or_lost_towns() {
    let rows = vec![
        contact(12, 1, 2),
        contact(13, 2, 1),
        contact(14, 3, 2),
        contact(14, 4, 5),
        contact(15, 3, 6),
        contact(15, 6, 4),
    ];
    let map = snapshot(12, &[1, 2, 3, 4, 5, 7], rows.clone());
    assert_eq!(map.groups, vec![vec![1, 2, 3], vec![4, 5], vec![7]]);
    assert_eq!(map.former, rows[4..]);
    assert_eq!(map.links.len(), 3);
    assert_eq!(map.links[0].deliveries, rows[..2]);
    assert_eq!(
        map.links[1].interruption,
        Interruption::Split {
            left: vec![1, 2],
            right: vec![3]
        }
    );
    assert_eq!(
        map.hubs,
        vec![Hub {
            town: 2,
            groups: vec![vec![1], vec![3]]
        }]
    );
    assert_eq!(
        snapshot(14, &[1, 2, 3], rows.clone()).groups,
        vec![vec![1], vec![2, 3]]
    );
    assert!(snapshot(97, &[1, 2, 3], rows).links.is_empty());
}

#[test]
fn shortest_alternative_is_stable_and_a_town_can_be_a_hub_without_a_bridge() {
    // Two triangles sharing #3. Four routes leave #3 but none connects
    // the two sides when #3 itself is gone.
    let rows = [(1, 2), (1, 3), (2, 3), (3, 4), (3, 5), (4, 5)].map(|(a, b)| contact(1, a, b));
    let graph = snapshot(1, &[5, 4, 3, 2, 1], rows.to_vec());
    assert!(graph
        .links
        .iter()
        .all(|l| matches!(l.interruption, Interruption::Alternative(_))));
    assert_eq!(
        graph.hubs,
        vec![Hub {
            town: 3,
            groups: vec![vec![1, 2], vec![4, 5]]
        }]
    );
    let diamond = snapshot(
        1,
        &[1, 2, 3, 4],
        vec![
            contact(1, 4, 1),
            contact(1, 4, 3),
            contact(1, 1, 3),
            contact(1, 4, 2),
            contact(1, 1, 2),
        ],
    );
    let edge = diamond.links.iter().find(|l| l.a == 1 && l.b == 4).unwrap();
    assert_eq!(edge.interruption, Interruption::Alternative(vec![1, 2, 4]));
}

fn caravan() -> (Journal, World, u32) {
    let mut w = World::new(4507, Preset::BoxWorld, 64).unwrap();
    let mut j = Journal::new(4507, Preset::BoxWorld, 64).unwrap();
    for x in [27, 35] {
        j.commit(
            &mut w,
            Command::Found {
                x,
                y: 30,
                culture: Culture::Dawnfolk,
            },
        )
        .unwrap();
    }
    j.commit(
        &mut w,
        Command::Decree {
            a: 1,
            b: 2,
            kind: Decree::Alliance,
        },
    )
    .unwrap();
    let Receipt::LandCaravan(id) = j
        .commit(
            &mut w,
            Command::LandCaravan {
                origin: 1,
                destination: 2,
            },
        )
        .unwrap()
    else {
        panic!("missing caravan")
    };
    (j, w, id)
}

#[test]
fn timber_and_stone_are_credited_at_different_ticks_and_in_opposite_directions() {
    let (mut j, mut w, id) = caravan();
    assert!(w.trade_winds(0).links.is_empty());
    while w
        .civilizations()
        .caravans()
        .first()
        .is_some_and(|c| !c.returning)
        && w.tick() < 30
    {
        j.advance(&mut w).unwrap();
    }
    let first = w.trade_winds(0);
    assert_eq!(
        first.links[0].deliveries,
        vec![Delivery {
            tick: w.tick(),
            from: 1,
            to: 2,
            goods: Exchange::CaravanTimber {
                caravan: id,
                units: 2
            }
        }]
    );
    let start = w.tick() + 1;
    while !w.civilizations().caravans().is_empty() && w.tick() < 60 {
        j.advance(&mut w).unwrap();
    }
    let bytes = j.encode();
    let before = w.canonical_bytes().unwrap();
    let map = w.trade_winds(start);
    assert_eq!(
        map.links[0].deliveries,
        vec![Delivery {
            tick: w.tick(),
            from: 2,
            to: 1,
            goods: Exchange::CaravanStone {
                caravan: id,
                units: 2
            }
        }]
    );
    assert_eq!(w.canonical_bytes().unwrap(), before);
    let (cold_j, cold) = Journal::reopen(&bytes).unwrap();
    assert_eq!(cold_j.encode(), bytes);
    assert_eq!(cold.trade_winds(start), map);
}

#[test]
fn refunded_caravan_is_not_a_delivery() {
    let (mut j, mut w, id) = caravan();
    j.advance(&mut w).unwrap();
    j.commit(&mut w, Command::CancelLandCaravan(id)).unwrap();
    j.advance(&mut w).unwrap();
    assert!(w
        .civilizations()
        .caravan_events()
        .any(|e| e.kind == CaravanEventKind::Refunded));
    assert!(w.trade_winds(0).links.is_empty());
}

#[test]
fn supply_does_not_reach_the_map_until_it_reaches_the_port() {
    let (mut j, mut w) = crate::harbor_pact::prepare().unwrap();
    j.commit(
        &mut w,
        Command::Supply {
            origin: 1,
            destination: 2,
        },
    )
    .unwrap();
    let start = w.tick();
    let count = |w: &World| {
        w.trade_winds(start)
            .links
            .iter()
            .flat_map(|l| &l.deliveries)
            .filter(|d| matches!(d.goods, Exchange::SupplyShip { rations: 12, .. }))
            .count()
    };
    assert_eq!(count(&w), 0);
    for _ in 0..20 {
        j.advance(&mut w).unwrap();
    }
    assert_eq!(count(&w), 1);
}
