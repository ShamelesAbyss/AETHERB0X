// SPDX-License-Identifier: Apache-2.0
//! The frontier records actual governments and paid expeditions, separately
//! from the reversible Trade Winds contact view. All inputs come from the world.
use super::{
    civilizations::{Accord, Decree, Job, Relation, Town},
    World,
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(crate) struct Realms {
    capitals: BTreeMap<u32, u32>,
    // Consecutive hostile occupation of an undefended hall.
    pressure: BTreeMap<u32, (u32, u32)>,
    // Defeated town -> victor, date of submission.
    protectorates: BTreeMap<u32, (u32, u64)>,
}
impl Realms {
    pub(crate) fn write(&self, out: &mut Vec<u8>) {
        for n in [
            self.capitals.len(),
            self.pressure.len(),
            self.protectorates.len(),
        ] {
            out.extend_from_slice(&(n as u32).to_le_bytes());
        }
        for (&a, &b) in &self.capitals {
            out.extend_from_slice(&a.to_le_bytes());
            out.extend_from_slice(&b.to_le_bytes());
        }
        for (&a, &(b, c)) in &self.pressure {
            for n in [a, b, c] {
                out.extend_from_slice(&n.to_le_bytes());
            }
        }
        for (&a, &(b, c)) in &self.protectorates {
            out.extend_from_slice(&a.to_le_bytes());
            out.extend_from_slice(&b.to_le_bytes());
            out.extend_from_slice(&c.to_le_bytes());
        }
    }
}

impl World {
    /// A sovereign town returns its own ID. An empty town has no court.
    pub fn capital_of(&self, town: u32) -> u32 {
        self.realms.capitals.get(&town).copied().unwrap_or(town)
    }
    pub fn realm_size(&self, town: u32) -> usize {
        let capital = self.capital_of(town);
        self.civilizations
            .towns()
            .iter()
            .filter(|t| t.residents > 0 && self.capital_of(t.id) == capital)
            .count()
    }
    pub fn protector_of(&self, town: u32) -> Option<u32> {
        self.realms.protectorates.get(&town).map(|p| p.0)
    }

    pub(crate) fn advance_realms(&mut self, tick: u64) {
        let live: Vec<_> = self
            .civilizations
            .towns()
            .iter()
            .copied()
            .filter(|t| t.residents > 0)
            .collect();
        if live.len() < 2 {
            self.realms = Realms::default();
            return;
        }
        self.resolve_halls(tick, &live);
        if tick % 8 == 0 {
            self.council_dispatch(tick, &live);
            self.elect_capitals(&live);
        }
    }

    // Fortresses must fall first. Only living patrols physically present at
    // a hostile hall count. A single skirmish cannot transfer sovereignty.
    fn resolve_halls(&mut self, tick: u64, live: &[Town]) {
        let civ = &self.civilizations;
        let ids: BTreeSet<_> = live.iter().map(|t| t.id).collect();
        self.realms.protectorates.retain(|town, (lord, when)| {
            ids.contains(town)
                && ids.contains(lord)
                && tick.saturating_sub(*when) < 192
                && civ.relation(*town, *lord) != Some(Relation::War)
        });
        let mut next = BTreeMap::new();
        let mut surrender = Vec::new();
        for t in live {
            if civ.fort_hp(t.id) > 0
                || !live
                    .iter()
                    .any(|e| e.id != t.id && civ.relation(e.id, t.id) == Some(Relation::War))
            {
                continue;
            }
            let mut attackers = BTreeMap::new();
            let mut defenders = 0;
            for w in civ.workers() {
                if w.hp == 0 || w.x.abs_diff(t.x) + w.y.abs_diff(t.y) > 1 || civ.worker_in_transit(w.id) {
                    continue;
                }
                if w.town == t.id {
                    defenders += 1;
                } else if w.job == Job::Patrol && civ.relation(w.town, t.id) == Some(Relation::War)
                {
                    *attackers.entry(w.town).or_insert(0usize) += 1;
                }
            }
            let Some((lord, army)) = attackers
                .into_iter()
                .max_by_key(|&(id, n)| (n, std::cmp::Reverse(id)))
            else {
                continue;
            };
            if army < 2 || army <= defenders {
                continue;
            }
            let days = self
                .realms
                .pressure
                .get(&t.id)
                .filter(|p| p.0 == lord)
                .map_or(1, |p| p.1 + 1);
            if days >= 8 {
                surrender.push((t.id, lord));
            } else {
                next.insert(t.id, (lord, days));
            }
        }
        self.realms.pressure = next;
        for (town, lord) in surrender {
            if self.decree(town, lord, Decree::Truce).is_ok() {
                self.realms.protectorates.remove(&lord);
                self.realms.protectorates.retain(|_, p| p.0 != town);
                self.realms.protectorates.insert(town, (lord, tick));
            }
        }
    }

    // Elect a seat from each connected alliance. A protectorate cannot
    // crown itself. A dissolved treaty changes the next election.
    fn elect_capitals(&mut self, live: &[Town]) {
        let mut unseen: BTreeSet<_> = live.iter().map(|t| t.id).collect();
        let mut seats = BTreeMap::new();
        while let Some(start) = unseen.pop_first() {
            let mut members = vec![start];
            let mut i = 0;
            while i < members.len() {
                let a = members[i];
                for b in live.iter().map(|t| t.id) {
                    if !unseen.contains(&b) {
                        continue;
                    }
                    let joined = if self.protector_of(a).is_some() || self.protector_of(b).is_some()
                    {
                        self.protector_of(a) == Some(b) || self.protector_of(b) == Some(a)
                    } else {
                        self.civilizations.accord(a, b) == Some(Accord::Alliance)
                    };
                    if joined {
                        unseen.remove(&b);
                        members.push(b);
                    }
                }
                i += 1;
            }
            let king = members
                .iter()
                .copied()
                .filter(|&id| self.protector_of(id).is_none())
                .max_by_key(|&id| {
                    (
                        self.civilizations.population(id),
                        self.civilizations.house_count(id),
                        std::cmp::Reverse(id),
                    )
                })
                .unwrap_or(start);
            for town in members {
                seats.insert(town, king);
            }
        }
        self.realms.capitals = seats;
    }

    // One port plans per council, rotating deterministically among its
    // neighbours. Native routes, cargo, crew, costs and cooldowns still apply.
    fn council_dispatch(&mut self, tick: u64, towns: &[Town]) {
        let turn = (tick / 8 - 1) as usize;
        let a = towns[turn % towns.len()];
        let mut others: Vec<_> = towns.iter().copied().filter(|b| b.id != a.id && self.civilizations.knows(a.id,b.id)).collect();
        if others.is_empty() {return;}
        others.sort_by_key(|b| (a.x.abs_diff(b.x) + a.y.abs_diff(b.y), b.id));
        let b = others[(turn / towns.len()) % others.len().min(5)];
        let rel = self.civilizations.relation(a.id, b.id);
        let pact = self.civilizations.accord(a.id, b.id);
        let reserve = 4 * u16::from(a.residents);
        if rel == Some(Relation::War) {
            if a.hungry_ticks > 12 && b.hungry_ticks > 12 {
                let _ = self.decree(a.id, b.id, Decree::Truce);
            } else if a.food > reserve && a.residents >= 4 {
                let launched =
                    self.civilizations.is_fortified(b.id) && self.launch_siege(a.id, b.id).is_ok();
                if !launched {
                    let _ = self.launch_raid(a.id, b.id);
                }
            }
            return;
        }
        let trading = self
            .civilizations
            .events()
            .rev()
            .filter(|e| {
                e.kind == super::civilizations::EventKind::Trade
                    && ((e.town, e.other) == (a.id, b.id) || (e.town, e.other) == (b.id, a.id))
                    && tick.saturating_sub(e.tick) <= 128
            })
            .take(2)
            .count()
            >= 2;
        if pact == Some(Accord::None)
            && (trading || a.culture == b.culture)
            && a.food >= reserve
            && b.food >= 2 * u16::from(b.residents)
            && self.protector_of(a.id).is_none()
            && self.protector_of(b.id).is_none()
            && (a.culture == b.culture || rel == Some(Relation::Trade))
        {
            let _ = self.decree(a.id, b.id, Decree::Alliance);
        }
        if a.food <= reserve || a.residents < 3 {
            return;
        }
        if self.civilizations.accord(a.id, b.id) == Some(Accord::Alliance) {
            if (b.food < 2 * u16::from(b.residents) || turn % 3 == 0)
                && self.launch_supply(a.id, b.id).is_ok()
            {
                return;
            }
            if self.launch_caravan(a.id, b.id).is_ok() {
                return;
            }
        }
        if a.culture == b.culture && a.residents > b.residents.saturating_add(2) {
            let _ = self.launch_voyage(a.id, b.id);
        }
    }
}
