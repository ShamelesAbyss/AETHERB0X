// SPDX-License-Identifier: Apache-2.0
//! A council the host may explicitly call while listening to the Pantheon.
//! A replay applies only the accepted ordinary command. The survey has no
//! stored state and never runs inside World::advance or a journal decoder.
use crate::{
    calamities::{CalamityKind, Encounter, ReceiptKind},
    civilizations::{
        Accord, CaravanEventKind, CivicDecisionKind, Decree, MaritimeKind, Relation, Town,
        DECREE_COOLDOWN_TICKS, FORT_STONE_COST, FORT_WOOD_COST, SUPPLY_FOOD, TRUCE_TICKS,
        VOYAGE_FOOD, VOYAGE_WOOD,
    },
    journal::{Command, Journal, JournalError},
    World, WorldError,
};
use eidolith::boss_engine::BossActionState;

#[cfg(test)]
#[path = "common_defense/tests.rs"]
mod tests;

const COUNCIL: u64 = 16;
const RESUPPLY: u64 = 3 * COUNCIL;
const NEIGHBORS: usize = 12;
const MAX_BIDS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Truce { a: u32, b: u32 },
    Alliance { a: u32, b: u32 },
    Supply { origin: u32, destination: u32 },
    Fortify { town: u32 },
    Barter { origin: u32, destination: u32 },
}

impl Decision {
    fn command(self) -> Command {
        match self {
            Self::Truce { a, b } => Command::Decree {
                a,
                b,
                kind: Decree::Truce,
            },
            Self::Alliance { a, b } => Command::Decree {
                a,
                b,
                kind: Decree::Alliance,
            },
            Self::Supply {
                origin,
                destination,
            } => Command::Supply {
                origin,
                destination,
            },
            Self::Fortify { town } => Command::Fortify(town),
            Self::Barter {
                origin,
                destination,
            } => Command::LandCaravan {
                origin,
                destination,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Response {
    pub tick: u64,
    pub boss: u32,
    pub kind: CalamityKind,
    pub decision: Decision,
}

impl Response {
    /// Announce a dispatch only. Delivery, loss and return belong to the
    /// voyage or caravan owner and can still change with the terrain.
    pub fn describe(&self, w: &World) -> String {
        let name = |id| w.town_name(id).unwrap_or_else(|| format!("Town {id}"));
        let beast = self.kind.label();
        match self.decision {
            Decision::Truce { a, b } => format!(
                "With {beast} threatening both towns, {} and {} called a truce until tick {}.",
                name(a), name(b), self.tick.saturating_add(TRUCE_TICKS)
            ),
            Decision::Alliance { a, b } => format!(
                "As the fight against {beast} continued, {} and {} turned their truce into an alliance.",
                name(a), name(b)
            ),
            Decision::Supply { origin, destination } => format!(
                "{} sent a ship carrying {SUPPLY_FOOD} food to {} as {beast} approached.",
                name(origin), name(destination)
            ),
            Decision::Fortify { town } => format!(
                "{} spent {FORT_WOOD_COST} timber and {FORT_STONE_COST} stone to build a fort against {beast}.",
                name(town)
            ),
            Decision::Barter { origin, destination } => format!(
                "With {beast} nearby, {} dispatched timber to {} in exchange for stone.",
                name(origin), name(destination)
            ),
        }
    }
}

#[derive(Clone, Copy)]
struct Site {
    town: Town,
    distance: u16,
    people: usize,
    exposed: bool,
    defended: bool,
}

impl Site {
    fn rations(self, rounds: usize) -> bool {
        usize::from(self.town.food) >= self.people * rounds
    }
    fn has_surplus(self, food_cost: u16) -> bool {
        usize::from(self.town.food.saturating_sub(food_cost)) >= 4 * self.people
    }
}

fn survey(w: &World, enemy: &Encounter) -> Vec<Site> {
    let c = w.civilizations();
    let mut sites = Vec::new();
    // Test against the living hitboxes. A tail entering a town counts
    // even when the head has already crossed its border.
    let parts: Vec<_> = enemy
        .boss
        .parts
        .iter()
        .filter(|p| !p.broken)
        .map(|p| (p.world_x.floor() as u16, p.world_y.floor() as u16))
        .collect();
    for &town in c.towns() {
        let Some(distance) = parts
            .iter()
            .map(|&(x, y)| x.abs_diff(town.x) + y.abs_diff(town.y))
            .min()
        else {
            continue;
        };
        if distance > 32 || town.residents == 0 || c.leader(town.id).is_none() {
            continue;
        }
        let reach = u16::from(town.radius.min(6)) + if enemy.boss.enraged { 6 } else { 4 };
        sites.push(Site {
            town,
            distance,
            exposed: distance <= reach,
            defended: c.is_fortified(town.id),
            people: c.population(town.id),
        });
    }
    sites.sort_unstable_by_key(|s| (!s.exposed, s.distance, s.town.id));
    sites.truncate(NEIGHBORS);
    sites
}

fn sustained(w: &World, id: u32, until: u64) -> bool {
    // A newly arrived monster cannot turn an old player truce into a
    // permanent alliance. Require a sighting by the truce date AND a
    // recent shot or an actual clash from this same identified creature.
    let began = until.saturating_sub(TRUCE_TICKS);
    let tick = w.tick();
    tick < until
        && tick.saturating_sub(began) >= DECREE_COOLDOWN_TICKS
        && w.calamities()
            .receipts()
            .any(|r| r.boss == id && r.tick <= began)
        && w.calamities().receipts().any(|r| {
            r.boss == id
                && tick.saturating_sub(r.tick) < COUNCIL
                && matches!(
                    r.kind,
                    ReceiptKind::Pattern { count: 1.. }
                        | ReceiptKind::DefenderHit {
                            damage_tenths: 1..,
                            ..
                        }
                        | ReceiptKind::Ward {
                            damage_tenths: 1..,
                            ..
                        }
                )
        })
}

fn proposals(w: &World) -> Vec<Response> {
    let c = w.civilizations();
    let tick = w.tick();
    let mut bids = Vec::new();
    for enemy in w.calamities().encounters() {
        if enemy.boss.action_state == BossActionState::Defeated || enemy.boss.hp <= 0.0 {
            continue;
        }
        let boss = enemy.boss.id;
        let sites = survey(w, enemy);
        let mut offer = |priority: u8, near: u16, far: u16, decision| {
            bids.push((
                (priority, near, far, boss),
                Response {
                    tick,
                    boss,
                    kind: enemy.kind,
                    decision,
                },
            ));
        };
        for &local in sites.iter().filter(|s| s.exposed) {
            let a = local.town.id;
            if !local.defended
                && local.distance <= 8
                && local.rations(1)
                && local.town.wood >= FORT_WOOD_COST
                && local.town.stone >= FORT_STONE_COST
            {
                offer(3, local.distance, 0, Decision::Fortify { town: a });
            }
            for &neighbor in &sites {
                let b = neighbor.town.id;
                if a == b {
                    continue;
                }
                let Some(accord) = c.accord(a, b) else {
                    continue;
                };
                let allied = accord == Accord::Alliance;
                if !allied && !c.knows(a, b) {
                    continue;
                }
                let relation = c.relation(a, b);
                if neighbor.exposed && a < b {
                    let near = local.distance.min(neighbor.distance);
                    let far = local.distance.max(neighbor.distance);
                    match (accord, relation) {
                        (Accord::None, Some(Relation::War)) => {
                            offer(0, near, far, Decision::Truce { a, b });
                        }
                        (Accord::Truce { until_tick }, _)
                            if local.rations(2)
                                && neighbor.rations(2)
                                && sustained(w, boss, until_tick) =>
                        {
                            offer(1, near, far, Decision::Alliance { a, b });
                        }
                        _ => (),
                    }
                }
                if relation == Some(Relation::War) {
                    continue;
                }
                let range =
                    local.town.x.abs_diff(neighbor.town.x) + local.town.y.abs_diff(neighbor.town.y);
                if allied
                    && range <= 32
                    && !local.rations(3)
                    && neighbor.town.wood >= VOYAGE_WOOD
                    && neighbor.has_surplus(VOYAGE_FOOD + SUPPLY_FOOD)
                    && !c.maritime_events().any(|event| {
                        event.kind == MaritimeKind::Launched
                            && event.destination == a
                            && event.cargo_food > 0
                            && tick.saturating_sub(event.tick) < RESUPPLY
                    })
                {
                    offer(
                        2,
                        local.distance,
                        range,
                        Decision::Supply {
                            origin: b,
                            destination: a,
                        },
                    );
                }
                // The ordinary outbound parcel is two timber for two
                // stone on return. Protect a donor's own fort and reserve.
                if range > 20
                    || local.defended
                    || !local.rations(1)
                    || !(allied || relation == Some(Relation::Trade))
                    || c.caravan_events().any(|event| {
                        event.kind == CaravanEventKind::Launched
                            && (event.origin == a && event.destination == b
                                || event.origin == b && event.destination == a)
                            && tick.saturating_sub(event.tick) < RESUPPLY
                    })
                {
                    continue;
                }
                if local.town.wood < FORT_WOOD_COST
                    && local.town.stone >= FORT_STONE_COST + 2
                    && neighbor.town.wood >= FORT_WOOD_COST + 2
                    && neighbor.has_surplus(2)
                {
                    offer(
                        4,
                        local.distance,
                        range,
                        Decision::Barter {
                            origin: b,
                            destination: a,
                        },
                    );
                } else if local.town.stone < FORT_STONE_COST
                    && local.town.wood >= FORT_WOOD_COST + 2
                    && neighbor.town.stone >= FORT_STONE_COST + 2
                    && local.has_surplus(2)
                {
                    offer(
                        4,
                        local.distance,
                        range,
                        Decision::Barter {
                            origin: a,
                            destination: b,
                        },
                    );
                }
            }
        }
    }
    // A stable sort preserves the settlement order for ties. The command
    // list and route checks stay bounded even on crowded late maps.
    bids.sort_by_key(|item| item.0);
    bids.into_iter().map(|(_, response)| response).collect()
}

/// Call only after the host's opt-in gate. Meet twice per civic year, away
/// from routine diplomacy ticks. Existing receipts prevent a second action
/// even after pausing and reopening on the same tick.
pub fn respond(w: &mut World, j: &mut Journal) -> Option<Response> {
    let tick = w.tick();
    let c = w.civilizations();
    if !w.is_frontier()
        || c.peaceful()
        || tick % COUNCIL != 4
        || tick != j.tick()
        || w.calamities().encounters().is_empty()
        || c.accord_events().any(|e| e.tick == tick)
        || c.decisions()
            .any(|d| d.tick == tick && d.kind == CivicDecisionKind::FortifiedHarbor)
        || c.caravan_events()
            .any(|e| e.tick == tick && e.kind == CaravanEventKind::Launched)
        || c.maritime_events()
            .any(|e| e.tick == tick && e.kind == MaritimeKind::Launched)
    {
        return None;
    }
    for response in proposals(w).into_iter().take(MAX_BIDS) {
        match j.commit(w, response.decision.command()) {
            Ok(_) => return Some(response),
            // A closed berth, a flooded hall or a cooldown can reject a
            // specific proposal. Journal ownership and budget errors stop
            // the whole meeting without authorizing a different path.
            Err(JournalError::World(
                WorldError::VoyageRejected(_)
                | WorldError::CaravanRejected(_)
                | WorldError::FortRejected(_)
                | WorldError::DecreeRejected(_),
            )) => continue,
            Err(_) => return None,
        }
    }
    None
}
