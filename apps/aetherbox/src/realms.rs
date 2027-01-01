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
            // Stagger deliberations. Each port gets a turn every four
            // councils even when the population spreads across the world.
            let turn = (tick / 8 - 1) as usize;
            for (index, &a) in live.iter().enumerate() {
                if index % 4 == turn % 4 {
                    self.council_dispatch(tick, a, &live);
                }
            }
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
                if w.hp == 0
                    || w.x.abs_diff(t.x) + w.y.abs_diff(t.y) > 1
                    || civ.worker_in_transit(w.id)
                {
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
                            && (!self.independent_civilizations()
                                || self.founding_house(a) == self.founding_house(b))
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

    /// A shoreline site touches at least one cell a ship can actually enter.
    pub fn has_harbor(&self, x: u16, y: u16) -> bool {
        [(1i16, 0i16), (0, 1), (-1, 0), (0, -1)]
            .into_iter()
            .any(|(dx, dy)| {
                let (Some(i), Some(j)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                else {
                    return false;
                };
                i < self.side()
                    && j < self.side()
                    && self
                        .cell(i, j)
                        .is_some_and(|c| super::civilizations::navigable(&c))
            })
    }

    /// Can two shores see each other's signal fires across open water?
    /// Signals can cross shoals but cannot pass through a headland. A
    /// captain must independently find a navigable route around shallows.
    pub fn harbor_sight(&self, a: (u16, u16), b: (u16, u16)) -> bool {
        let ((x, y), (u, v)) = (a.min(b), a.max(b));
        if u >= self.side() || y.max(v) >= self.side() {
            return false;
        }
        let dx = u - x;
        let span = dx + y.abs_diff(v);
        if !(2..=20).contains(&span)
            || ![a, b].into_iter().all(|(x, y)| {
                self.cell(x, y).is_some_and(|c| {
                    c.material.is_solid()
                        && c.water_mu <= 32
                        && c.lava_mu == 0
                        && c.ice_mu == 0
                        && !c.burning
                })
            })
        {
            return false;
        }
        (1..span).all(|step| {
            let east = (step * dx + span / 2) / span;
            let lat = step - east;
            let row = if y > v { y - lat } else { y + lat };
            self.cell(x + east, row)
                .is_some_and(|c| c.water_mu > 32 && c.ice_mu < 64 && !c.burning && c.lava_mu == 0)
        }) && super::civilizations::sea_route(self.side(), (x, y), (u, v), &|i, j| self.cell(i, j))
            .is_some()
    }

    // Survey short crossings on the line of a blocked trade route. Building
    // spends local timber and is distinct from the paid journey that uses it.
    fn cross_market(&mut self, a: Town, b: Town) {
        use super::footbridges::{BridgeAxis, BridgeSpec, Footbridge, MAX_WATER, MIN_WATER};
        let dist = |x: u16, y: u16, i: u16, j: u16| x.abs_diff(i) + y.abs_diff(j);
        let length = dist(a.x, a.y, b.x, b.y);
        if length > 18 {
            return;
        }
        let built: Vec<_> = self
            .footbridges()
            .into_iter()
            .flat_map(|f| f.bridges())
            .copied()
            .filter(|span| {
                let (x, y) = span.spec.wet;
                dist(a.x, a.y, x, y) + dist(x, y, b.x, b.y) <= length + 2 && self.bridge_live(*span)
            })
            .collect();
        for bridge in built {
            if self.launch_bridge_caravan(a.id, b.id, bridge.id).is_ok() {
                return;
            }
        }
        if a.wood < 12
            || self
                .footbridges()
                .is_some_and(|f| f.bridges().iter().any(|p| p.spec.town == a.id))
        {
            return;
        }
        let reach = u16::from(a.radius).min(6) + 1;
        for y in a.y.saturating_sub(reach)..=(a.y + reach).min(self.side() - 1) {
            for x in a.x.saturating_sub(reach)..=(a.x + reach).min(self.side() - 1) {
                if dist(a.x, a.y, x, y) + dist(x, y, b.x, b.y) > length + 2
                    || !self
                        .cell(x, y)
                        .is_some_and(|c| (MIN_WATER..=MAX_WATER).contains(&c.water_mu))
                {
                    continue;
                }
                for axis in [BridgeAxis::EastWest, BridgeAxis::NorthSouth] {
                    let spec = BridgeSpec {
                        town: a.id,
                        wet: (x, y),
                        axis,
                    };
                    let Some([l, r]) = (Footbridge { id: 0, spec }).banks() else {
                        continue;
                    };
                    let via = |u: (u16, u16), v: (u16, u16)| {
                        dist(a.x, a.y, u.0, u.1) + 2 + dist(v.0, v.1, b.x, b.y)
                    };
                    if via(l, r).min(via(r, l)) > length + 2 {
                        continue;
                    }
                    if let Ok(id) = self.build_footbridge(spec) {
                        let _ = self.launch_bridge_caravan(a.id, b.id, id);
                        return;
                    }
                }
            }
        }
    }

    fn council_dispatch(&mut self, tick: u64, a: Town, towns: &[Town]) {
        let turn = ((tick / 8 - 1) / 4) as usize;
        if self.preset.is_forged() && self.has_harbor(a.x, a.y) {
            for &b in towns {
                if b.id != a.id
                    && !self.civilizations.knows(a.id, b.id)
                    && self.harbor_sight((a.x, a.y), (b.x, b.y))
                {
                    self.civilizations.exchange_signals(a, b);
                }
            }
        }
        let mut others: Vec<_> = towns
            .iter()
            .copied()
            .filter(|b| b.id != a.id && self.civilizations.knows(a.id, b.id))
            .collect();
        if others.is_empty() {
            return;
        }
        others.sort_by_key(|b| (a.x.abs_diff(b.x) + a.y.abs_diff(b.y), b.id));
        let reserve = 4 * u16::from(a.residents);
        // A crew must be standing in a real shoreline hall, and an entire
        // deep-water lane must exist. Aid goes to less well stocked allies.
        if a.food > reserve + 16 && a.residents >= 4 && a.wood >= 12 && self.has_harbor(a.x, a.y) {
            let mut ports: Vec<_> = others
                .iter()
                .filter(|t| self.has_harbor(t.x, t.y))
                .collect();
            ports.sort_by_key(|p| p.food / u16::from(p.residents));
            for p in ports.into_iter().take(4) {
                // A surplus port and an established trading partner can
                // agree to supply by sea without first completing two land
                // caravans. A signal does not create a treaty at first sight.
                if self.preset.is_forged()
                    && self.civilizations.accord(a.id, p.id) == Some(Accord::None)
                    && self.civilizations.relation(a.id, p.id) == Some(Relation::Trade)
                    && self.protector_of(a.id).is_none()
                    && self.protector_of(p.id).is_none()
                    && a.food / u16::from(a.residents) > p.food / u16::from(p.residents) + 1
                    && self.harbor_sight((a.x, a.y), (p.x, p.y))
                {
                    let _ = self.decree(a.id, p.id, Decree::Alliance);
                }
                if self.civilizations.accord(a.id, p.id) == Some(Accord::Alliance)
                    && a.food / u16::from(a.residents) > p.food / u16::from(p.residents) + 1
                    && self.launch_supply(a.id, p.id).is_ok()
                {
                    return;
                }
                if self.civilizations.can_resettle(a, *p)
                    && a.residents > p.residents.saturating_add(3)
                    && self.launch_voyage(a.id, p.id).is_ok()
                {
                    return;
                }
            }
        }
        let b = others[turn % others.len().min(5)];
        let rel = self.civilizations.relation(a.id, b.id);
        let pact = self.civilizations.accord(a.id, b.id);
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
            && (trading || self.civilizations.same_house(a, b))
            && a.food >= reserve
            && b.food >= 2 * u16::from(b.residents)
            && self.protector_of(a.id).is_none()
            && self.protector_of(b.id).is_none()
            && (self.civilizations.same_house(a, b) || rel == Some(Relation::Trade))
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
        }
        if (rel == Some(Relation::Trade)
            || self.civilizations.accord(a.id, b.id) == Some(Accord::Alliance))
            && a.wood >= 8
            && b.stone >= 4
            && a.stone < 500
            && b.wood < 500
        {
            match self.launch_caravan(a.id, b.id) {
                Ok(_) => return,
                Err(super::WorldError::CaravanRejected(
                    super::civilizations::CaravanError::NoRoute,
                )) => {
                    self.cross_market(a, b);
                }
                _ => {}
            }
        }
        if self.civilizations.can_resettle(a, b) && a.residents > b.residents.saturating_add(2) {
            let _ = self.launch_voyage(a.id, b.id);
        }
    }
}

crate::civilizations::freezer::fields!(Realms {
    capitals,
    pressure,
    protectorates
});

#[cfg(test)]
mod beacons {
    use super::*;
    use crate::{civilizations::Culture, Preset};
    use eidolith::entropy::{EntropyCell, EntropyMaterial};

    fn harbor(preset: Preset) -> World {
        let mut w = World::new_dominion(42, preset, 64, false, true).unwrap();
        for x in 12..=31 {
            w.surface
                .set_cell(
                    x,
                    20,
                    EntropyCell {
                        material: EntropyMaterial::Soil,
                        water_mu: if matches!(x, 12 | 24 | 31) { 0 } else { 320 },
                        ..Default::default()
                    },
                )
                .unwrap();
        }
        w.found(Culture::Dawnfolk, 12, 20).unwrap();
        w.found(Culture::Verdant, 24, 20).unwrap();
        w
    }

    #[test]
    fn occupied_ports_require_open_water_and_do_not_rewrite_historical_laws() {
        let mut w = harbor(Preset::BlankCanvas);
        let mut old = harbor(Preset::Watershed);
        for world in [&w, &old] {
            assert!(world.harbor_sight((12, 20), (24, 20)));
            assert!(world.harbor_sight((24, 20), (12, 20)));
            assert!(!world.harbor_sight((12, 20), (31, 20)));
            assert!(!world.harbor_sight((12, 20), (33, 20)));
            assert!(!world.harbor_sight((12, 20), (64, 20)));
            assert!(!world.civilizations().knows(1, 2));
        }
        old.advance_realms(8);
        assert!(!old.civilizations().knows(1, 2));
        let clear = w.cell(18, 20).unwrap();
        for obstruction in [
            EntropyCell {
                water_mu: 0,
                ..clear
            },
            EntropyCell {
                water_mu: 159,
                ..clear
            },
            EntropyCell {
                ice_mu: 64,
                ..clear
            },
            EntropyCell {
                burning: true,
                ..clear
            },
            EntropyCell {
                lava_mu: 1,
                ..clear
            },
        ] {
            w.surface.set_cell(18, 20, obstruction).unwrap();
            assert!(!w.harbor_sight((12, 20), (24, 20)));
            w.advance_realms(8);
            assert!(!w.civilizations().knows(1, 2));
        }
        for x in 17..=19 {
            w.surface.set_cell(x, 19, clear).unwrap();
        }
        // A land spit blocks signals, even when a boat can go around it.
        w.surface
            .set_cell(
                18,
                20,
                EntropyCell {
                    water_mu: 0,
                    ..clear
                },
            )
            .unwrap();
        assert!(!w.harbor_sight((12, 20), (24, 20)));
        w.surface
            .set_cell(
                18,
                20,
                EntropyCell {
                    water_mu: 159,
                    ..clear
                },
            )
            .unwrap();
        assert!(w.harbor_sight((12, 20), (24, 20)));
        w.advance_realms(8);
        assert!(w.civilizations().knows(1, 2));
        assert_eq!(w.civilizations().accord(1, 2), Some(Accord::None));
        assert!(w.civilizations().voyages().is_empty());
    }
}
