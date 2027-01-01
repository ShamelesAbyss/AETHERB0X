// SPDX-License-Identifier: Apache-2.0
//! Recent deeds of living residents. A title is derived from a retained receipt,
//! never from a job, a surname or an uncredited victory. No extra save state.
use crate::{
    calamities::ReceiptKind,
    chronicle::TICKS_PER_YEAR,
    civilizations::{
        worker_name, Accord, CampaignPhase, CaravanEvent, CaravanEventKind, Cargo,
        CivicDecisionKind, Decree, EventKind, MaritimeKind, Relation, VoyagePurpose, Worker,
        TRUCE_TICKS,
    },
    journal::{Command, Journal, Receipt},
    kinship::FamilyChange,
    World,
};
use std::collections::BTreeSet;

#[cfg(test)]
#[path = "renown/tests.rs"]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Founded,
    RaisedHome,
    BroughtStone { partner: u32, units: u16 },
    Supplied { partner: u32, food: u16 },
    Breached { partner: u32 },
    Allied { partner: u32 },
    Wounded { boss: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Honor {
    pub worker: u32,
    pub tick: u64,
    pub town: u32,
    pub deed: Deed,
}

fn alive(w: &World, id: u32) -> Option<&Worker> {
    let people = w.civilizations().workers();
    let i = people.binary_search_by_key(&id, |a| a.id).ok()?;
    (people[i].hp > 0).then_some(&people[i])
}

fn place(w: &World, id: u32) -> String {
    w.town_name(id).unwrap_or_else(|| format!("Town {id}"))
}

fn name(w: &World, id: u32) -> String {
    alive(w, id)
        .and_then(|a| w.civilizations().towns().iter().find(|t| t.id == a.town))
        .map(|t| worker_name(id, t.culture))
        .unwrap_or_else(|| format!("Resident {id}"))
}

impl Honor {
    pub fn title(&self) -> &'static str {
        match self.deed {
            Deed::Founded => "Town Founder",
            Deed::RaisedHome => "Hearthwright",
            Deed::BroughtStone { .. } => "Stone Courier",
            Deed::Supplied { .. } => "Breadrunner",
            Deed::Breached { .. } => "Wallbreaker",
            Deed::Allied { .. } => "Pact Keeper",
            Deed::Wounded { .. } => "Battle-scarred",
        }
    }

    fn account(&self, w: &World) -> String {
        let deed = match self.deed {
            Deed::Founded => format!("founded {}", place(w, self.town)),
            Deed::RaisedHome => format!("finished a home in {}", place(w, self.town)),
            Deed::BroughtStone { partner, units } => {
                format!("brought {units} stone home from {}", place(w, partner))
            }
            Deed::Supplied { partner, food } => {
                format!("delivered {food} food to {}", place(w, partner))
            }
            Deed::Breached { partner } => format!("breached the fort at {}", place(w, partner)),
            Deed::Allied { partner } => format!("signed an alliance with {}", place(w, partner)),
            Deed::Wounded { boss } => {
                let enemy = w
                    .calamities()
                    .encounters()
                    .iter()
                    .find(|e| e.boss.id == boss)
                    .map(|e| e.kind.label())
                    .unwrap_or("a monster");
                format!("survived a hit from {enemy}")
            }
        };
        format!("{} · {deed} at tick {}", self.title(), self.tick)
    }

    pub fn describe(&self, w: &World) -> String {
        format!("{} · {}", name(w, self.worker), self.account(w))
    }
}

// Returned timber is a refund. The incoming stone parcel alone proves both
// an actual exchange and the credit of the goods to the home settlement.
fn completed(e: &CaravanEvent) -> bool {
    e.kind == CaravanEventKind::Returned && e.cargo == Cargo::Stone && e.units > 0
}

fn recorded(w: &World, only: Option<u32>) -> Vec<Honor> {
    let mut out = Vec::new();
    if !w.is_frontier() {
        return out;
    }
    let c = w.civilizations();
    let mut add = |worker, tick, town, deed| {
        if only.map_or(true, |id| worker == id) && alive(w, worker).is_some() {
            out.push(Honor {
                worker,
                tick,
                town,
                deed,
            });
        }
    };
    if let Some((_, events)) = w.family_history() {
        for event in events {
            if let FamilyChange::Founded { resident, .. } = event.change {
                add(resident, event.tick, event.town, Deed::Founded);
            }
        }
    }
    for d in c.decisions() {
        let deed = match d.kind {
            CivicDecisionKind::CompletedHouse => Deed::RaisedHome,
            CivicDecisionKind::FortBreached if d.value > 0 => Deed::Breached { partner: d.other },
            CivicDecisionKind::SignedAlliance => Deed::Allied { partner: d.other },
            _ => continue,
        };
        add(d.actor_id, d.tick, d.town, deed);
    }
    for e in c.caravan_events().filter(|e| completed(e)) {
        add(
            e.crew,
            e.tick,
            e.origin,
            Deed::BroughtStone {
                partner: e.destination,
                units: e.units,
            },
        );
    }
    for e in c.maritime_events() {
        if e.kind == MaritimeKind::Delivered
            && e.purpose == VoyagePurpose::Supply
            && e.cargo_food > 0
        {
            add(
                e.passenger,
                e.tick,
                e.origin,
                Deed::Supplied {
                    partner: e.destination,
                    food: e.cargo_food,
                },
            );
        }
    }
    for r in w.calamities().receipts() {
        if let ReceiptKind::DefenderHit {
            worker_id,
            damage_tenths: 1..,
        } = r.kind
        {
            if let Some(a) = alive(w, worker_id) {
                add(worker_id, r.tick, a.town, Deed::Wounded { boss: r.boss });
            }
        }
    }
    out.sort_by_key(|h| (std::cmp::Reverse(h.tick), h.worker));
    out
}

/// One most recent deed per distinct title, newest first. The native
/// receipt histories are finite, so recognition can fade with time.
pub fn earned(w: &World, worker: u32) -> Vec<Honor> {
    if alive(w, worker).is_none() {
        return Vec::new();
    }
    let mut seen = BTreeSet::new();
    let mut honors = recorded(w, Some(worker));
    honors.retain(|h| seen.insert(h.title()));
    honors
}

pub fn title(w: &World, worker: u32) -> Option<&'static str> {
    earned(w, worker).first().map(Honor::title)
}

pub fn inspect(w: &World, worker: u32) -> Option<String> {
    let honors = earned(w, worker);
    (!honors.is_empty()).then(|| {
        honors
            .iter()
            .take(2)
            .map(|h| h.account(w))
            .collect::<Vec<_>>()
            .join("\n")
    })
}

/// The player can follow each person directly, so skip residents who died
/// and show every living worker at most once.
pub fn roll(w: &World, limit: usize) -> Vec<Honor> {
    if limit == 0 {
        return Vec::new();
    }
    let mut seen = BTreeSet::new();
    recorded(w, None)
        .into_iter()
        .filter(|h| seen.insert(h.worker))
        .take(limit)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Appeal {
    pub worker: u32,
    pub town: u32,
    pub partner: u32,
    pub returned: u64,
    pub tick: u64,
    pub captain: bool,
}

impl Appeal {
    pub fn describe(&self, w: &World) -> String {
        let role = if self.captain { "Captain" } else { "Courier" };
        format!("{role} {} remembered the stone run to {} at tick {}. {} agreed to a truce until tick {}.",
            name(w,self.worker),place(w,self.partner), self.returned,
            place(w,self.town), self.tick.saturating_add(TRUCE_TICKS))
    }
}

fn petition(w: &World, e: &CaravanEvent) -> Option<Appeal> {
    let tick = w.tick();
    let c = w.civilizations();
    let (town, partner, worker) = (e.origin, e.destination, e.crew);
    if !completed(e)
        || tick.checked_sub(e.tick)? > 4 * TICKS_PER_YEAR
        || c.relation(town, partner) != Some(Relation::War)
        || c.accord(town, partner) != Some(Accord::None)
        || !c.knows(town, partner)
    {
        return None;
    }
    let war = c.events().rev().find(|r| {
        r.kind == EventKind::War
            && ((r.town, r.other) == (town, partner) || (r.town, r.other) == (partner, town))
    })?;
    if e.tick >= war.tick || tick.checked_sub(war.tick)? >= 16 {
        return None;
    }
    let resident = alive(w, worker)?;
    if resident.town != town
        || c.is_hauling(worker)
        || c.leader(town).is_none()
        || c.leader(partner).is_none()
    {
        return None;
    }
    let captain = match c.campaign_role(worker) {
        Some((target, true)) if target == partner => {
            if !c.campaigns().iter().any(|a| {
                a.origin == town
                    && a.target == partner
                    && a.roster.first() == Some(&worker)
                    // A march can encounter an outlying patrol before reaching town.
                    // The captain gets one hearing interval after first blood.
                    && a.first_contact.map_or(true, |hit| tick.saturating_sub(hit) < 4)
                    && matches!(a.phase, CampaignPhase::March | CampaignPhase::Muster)
            }) {
                return None;
            }
            true
        }
        None => {
            let t = c.towns().iter().find(|t| t.id == town)?;
            if resident.x.abs_diff(t.x) + resident.y.abs_diff(t.y) > 2
                || c.voyages().iter().any(|v| v.passenger == worker)
                || c.caravans().iter().any(|v| v.crew == worker)
                || c.expeditions().any(|m| m.worker_id == worker)
                || w.farmhand(town).is_some_and(|order| order.worker == worker)
            {
                return None;
            }
            false
        }
        _ => return None,
    };
    Some(Appeal {
        worker,
        town,
        partner,
        tick,
        returned: e.tick,
        captain,
    })
}

/// The opt-in Pantheon calls this after a simulation step. Only an ordinary
/// accepted decree changes the world. A replay does not run new hearings.
pub fn respond(w: &mut World, j: &mut Journal) -> Option<Appeal> {
    let tick = w.tick();
    let c = w.civilizations();
    if !w.is_frontier()
        || c.peaceful()
        || tick != j.tick()
        || tick % 16 != 12
        || c.accord_events().any(|e| e.tick == tick)
    {
        return None;
    }
    let appeal = c.caravan_events().rev().find_map(|e| petition(w, e))?;
    let Receipt::Decreed = j
        .commit(
            w,
            Command::Decree {
                a: appeal.town,
                b: appeal.partner,
                kind: Decree::Truce,
            },
        )
        .ok()?
    else {
        return None;
    };
    Some(appeal)
}
