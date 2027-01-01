// SPDX-License-Identifier: Apache-2.0
//! A map of witnessed exchanges between populated towns. This is contact
//! through delivered goods, not a promise of a currently navigable route.
//! Each input log is bounded independently. No missing history is inferred.

use crate::{
    civilizations::{
        AccordEventKind, CaravanEventKind, Cargo, Civilizations, EventKind, MaritimeKind,
        VoyagePurpose,
    },
    World,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Ledger {
    Civic,
    Caravans,
    Accords,
    Voyages,
}

/// Coverage of the entire retained log, before filtering for deliveries.
/// The first retained tick need not be the beginning of that town's history.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LogSpan {
    pub ledger: Ledger,
    pub oldest_tick: Option<u64>,
    pub records: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Exchange {
    /// One simultaneous swap. Timber goes from source to destination and
    /// the stone travels the opposite way during the same civic decision.
    LocalBarter {
        timber: u32,
        stone: u32,
    },
    /// The distant town received timber. Its stone is still in transit.
    CaravanTimber {
        caravan: u32,
        units: u16,
    },
    /// Stone was credited back at the caravan's home town.
    CaravanStone {
        caravan: u32,
        units: u16,
    },
    AlliedFood {
        rations: u64,
    },
    SupplyShip {
        passenger: u32,
        rations: u16,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Delivery {
    pub tick: u64,
    pub from: u32,
    pub to: u32,
    pub goods: Exchange,
}

/// What if every observed exchange between these two towns ceased?
/// Other disconnected components never count as casualties of this cut.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Interruption {
    /// Two sorted sets of town IDs on opposite sides of a graph bridge.
    Split { left: Vec<u32>, right: Vec<u32> },
    /// A shortest chain of other contacts, including both endpoints.
    Alternative(Vec<u32>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TradeLink {
    pub a: u32,
    pub b: u32,
    /// Actual direction and quantities, in tick order. On a tie the independent
    /// logs are listed in ledger order without claiming a sub-tick chronology.
    pub deliveries: Vec<Delivery>,
    pub interruption: Interruption,
}

/// A town whose removal would separate at least two surviving groups.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Hub {
    pub town: u32,
    pub groups: Vec<Vec<u32>>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TradeWinds {
    pub since: u64,
    pub through: u64,
    pub coverage: [LogSpan; 4],
    /// Connected components include single populated towns without deliveries.
    pub groups: Vec<Vec<u32>>,
    pub links: Vec<TradeLink>,
    pub hubs: Vec<Hub>,
    /// Historical evidence involving a town that has since lost its population.
    /// Empty settlements cannot relay present contact.
    pub former: Vec<Delivery>,
}

impl World {
    /// Query retained receipts from the inclusive tick onward. Directions
    /// remain on each receipt. Contact itself is undirected, so even a one-way
    /// shipment links two towns without implying a return shipment.
    pub fn trade_winds(&self, since: u64) -> TradeWinds {
        let civ = self.civilizations();
        let (coverage, deliveries) = ledger(civ);
        network(
            since,
            self.tick(),
            coverage,
            civ.towns().iter().filter(|t| t.residents > 0).map(|t| t.id),
            deliveries,
        )
    }
}

fn read_log<T>(
    ledger: Ledger,
    events: impl Iterator<Item = T>,
    mut read: impl FnMut(T) -> u64,
) -> LogSpan {
    let mut span = LogSpan {
        ledger,
        oldest_tick: None,
        records: 0,
    };
    for e in events {
        let tick = read(e);
        span.oldest_tick.get_or_insert(tick);
        span.records += 1;
    }
    span
}

fn ledger(civ: &Civilizations) -> ([LogSpan; 4], Vec<Delivery>) {
    let mut rows = Vec::new();
    let civic = read_log(Ledger::Civic, civ.events(), |e| {
        if e.kind == EventKind::Trade {
            // Civilizations records a symmetric timber-for-stone swap as
            // one combined quantity, with the timber giver first.
            rows.push(Delivery {
                tick: e.tick,
                from: e.town,
                to: e.other,
                goods: Exchange::LocalBarter {
                    timber: e.value / 2,
                    stone: e.value / 2,
                },
            });
        }
        e.tick
    });
    let caravans = read_log(Ledger::Caravans, civ.caravan_events(), |e| {
        match (e.kind, e.cargo) {
            // At the exchange the crew has already swapped its parcel.
            (CaravanEventKind::Exchanged, Cargo::Stone) => rows.push(Delivery {
                tick: e.tick,
                from: e.origin,
                to: e.destination,
                goods: Exchange::CaravanTimber {
                    caravan: e.id,
                    units: e.units,
                },
            }),
            (CaravanEventKind::Returned, Cargo::Stone) => rows.push(Delivery {
                tick: e.tick,
                from: e.destination,
                to: e.origin,
                goods: Exchange::CaravanStone {
                    caravan: e.id,
                    units: e.units,
                },
            }),
            // Returning with the original timber is a refund, not an exchange.
            _ => {}
        }
        e.tick
    });
    let accords = read_log(Ledger::Accords, civ.accord_events(), |e| {
        if e.kind == AccordEventKind::AlliedAid {
            rows.push(Delivery {
                tick: e.tick,
                from: e.a,
                to: e.b,
                goods: Exchange::AlliedFood { rations: e.value },
            });
        }
        e.tick
    });
    let voyages = read_log(Ledger::Voyages, civ.maritime_events(), |e| {
        if e.kind == MaritimeKind::Delivered && e.purpose == VoyagePurpose::Supply {
            rows.push(Delivery {
                tick: e.tick,
                from: e.origin,
                to: e.destination,
                goods: Exchange::SupplyShip {
                    passenger: e.passenger,
                    rations: e.cargo_food,
                },
            });
        }
        e.tick
    });
    rows.sort_by_key(|row| row.tick);
    ([civic, caravans, accords, voyages], rows)
}

type Graph = BTreeMap<u32, BTreeSet<u32>>;

fn network(
    since: u64,
    through: u64,
    coverage: [LogSpan; 4],
    towns: impl Iterator<Item = u32>,
    deliveries: Vec<Delivery>,
) -> TradeWinds {
    let mut graph: Graph = towns.map(|t| (t, BTreeSet::new())).collect();
    let mut traffic = BTreeMap::<(u32, u32), Vec<Delivery>>::new();
    let mut former = Vec::new();
    for row in deliveries {
        if row.tick < since || row.tick > through {
            continue;
        }
        let (a, b) = (row.from.min(row.to), row.from.max(row.to));
        if !graph.contains_key(&a) || !graph.contains_key(&b) {
            former.push(row);
            continue;
        }
        graph.get_mut(&a).unwrap().insert(b);
        graph.get_mut(&b).unwrap().insert(a);
        traffic.entry((a, b)).or_default().push(row);
    }

    // At most twelve towns. A bounded walk per pair also gives an actual
    // alternative path, and keeps repeated shipments from creating fake detours.
    let mut links = Vec::new();
    for ((a, b), deliveries) in traffic {
        let reached = walk(&graph, a, Some((a, b)), None);
        let interruption = if reached.contains_key(&b) {
            let mut path = vec![b];
            let mut town = b;
            while town != a {
                town = reached[&town];
                path.push(town);
            }
            path.reverse();
            Interruption::Alternative(path)
        } else {
            Interruption::Split {
                left: reached.into_keys().collect(),
                right: walk(&graph, b, Some((a, b)), None).into_keys().collect(),
            }
        };
        links.push(TradeLink {
            a,
            b,
            deliveries,
            interruption,
        });
    }
    let groups = components(&graph, graph.keys().copied(), None);
    let mut hubs = Vec::new();
    for (&town, neighbors) in &graph {
        if neighbors.len() < 2 {
            continue;
        }
        let groups = components(&graph, neighbors.iter().copied(), Some(town));
        if groups.len() >= 2 {
            hubs.push(Hub { town, groups });
        }
    }
    TradeWinds {
        since,
        through,
        coverage,
        groups,
        links,
        hubs,
        former,
    }
}

fn components(
    graph: &Graph,
    starts: impl Iterator<Item = u32>,
    skip: Option<u32>,
) -> Vec<Vec<u32>> {
    let mut seen = BTreeSet::new();
    let mut groups = Vec::new();
    for town in starts {
        if !seen.contains(&town) {
            let group: Vec<_> = walk(graph, town, None, skip).into_keys().collect();
            seen.extend(group.iter().copied());
            groups.push(group);
        }
    }
    groups.sort();
    groups
}

/// Sorted neighbors break ties between equal-length chains deterministically.
fn walk(
    graph: &Graph,
    start: u32,
    omit_pair: Option<(u32, u32)>,
    omit_town: Option<u32>,
) -> BTreeMap<u32, u32> {
    let mut reached = BTreeMap::from([(start, start)]);
    let mut queue = VecDeque::from([start]);
    while let Some(a) = queue.pop_front() {
        for &b in &graph[&a] {
            if omit_town == Some(b)
                || omit_pair == Some((a.min(b), a.max(b)))
                || reached.contains_key(&b)
            {
                continue;
            }
            reached.insert(b, a);
            queue.push_back(b);
        }
    }
    reached
}

#[cfg(test)]
mod tests;
