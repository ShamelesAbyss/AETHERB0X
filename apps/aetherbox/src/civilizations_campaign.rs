// SPDX-License-Identifier: Apache-2.0
//! Frontier councils share reports of reachable territory. Orders commit
//! living workers and food. The renderer only reads the resulting roster.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[path = "civilizations/frozen_councils.rs"]
mod frozen_councils;

type Pair = (u32, u32);
fn pair(a: u32, b: u32) -> Pair {
    (a.min(b), a.max(b))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CampaignPhase {
    Muster,
    March,
    Hold,
    Return,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Campaign {
    pub origin: u32,
    pub target: u32,
    pub ruler: u32,
    pub objective: Tile,
    pub cause: DisputeCause,
    pub ordered: u64,
    pub phase: CampaignPhase,
    pub roster: Vec<u32>,
    pub food: u16,
    pub first_contact: Option<u64>,
    pub mustered: usize,
    route: Vec<Tile>,
    cursor: usize,
    stalled: u8,
}

#[derive(Default)]
pub(super) struct Councils {
    pub(super) totals: [usize;4],
    pub(super) peaceful: bool,
    contacts: BTreeSet<Pair>,
    claims: BTreeMap<Pair, u16>,
    pub(super) armies: Vec<Campaign>,
    roles: BTreeMap<u32, (u32, bool)>,
    cooldown: BTreeMap<Pair, u64>,
    orders: u64,
    finishes: u64,
}

impl Civilizations {
    pub fn campaign_role(&self, id: u32) -> Option<(u32, bool)> {
        self.councils.roles.get(&id).copied()
    }
    pub fn campaigns(&self) -> &[Campaign] {
        &self.councils.armies
    }
    pub fn campaign_counts(&self) -> (u64, u64) {
        (self.councils.orders, self.councils.finishes)
    }
    pub fn knows(&self, a: u32, b: u32) -> bool {
        self.councils.contacts.contains(&pair(a, b))
    }
    pub fn known_pairs(&self) -> usize {
        self.councils.contacts.len()
    }
    // A clear water line alone is insufficient. Both harbors need a
    // living watch at the hall or one step away to exchange signals.
    pub(crate) fn exchange_signals(&mut self, a: Town, b: Town) {
        if [a, b].into_iter().all(|town| {
            self.workers.iter().any(|w| {
                w.town == town.id
                    && w.hp > 0
                    && distance((w.x, w.y), (town.x, town.y)) <= 1
                    && !self.worker_away(w.id)
            })
        }) {
            self.councils.contacts.insert(pair(a.id, b.id));
        }
    }
    pub(super) fn report_founding(&mut self,origin:u32,child:u32){
        self.councils.contacts.insert(pair(origin,child));
    }
    pub(crate) fn live_totals(&self)->(usize,usize,usize,usize,usize){
        let [births,losses,trades,wars]=self.councils.totals;
        (births,losses,self.known_pairs(),trades,wars)
    }
    pub fn peaceful(&self) -> bool {
        self.councils.peaceful
    }
    pub(crate) fn founding_peace(&mut self) {
        self.councils.peaceful = true;
    }

    // A report requires an actual encounter. Bin visitors by tile so a busy
    // market observes a foreign party once, independent of its headcount.
    pub(super) fn observe_contacts(&mut self) {
        let mut seen = BTreeMap::<Tile, BTreeSet<u32>>::new();
        for w in &self.workers {
            if w.hp == 0 || self.worker_in_transit(w.id) {
                continue;
            }
            seen.entry((w.x, w.y)).or_default().insert(w.town);
        }
        for (&(x, y), here) in &seen {
            for dx in 0i16..=3 {
                for dy in dx - 3..=3 - dx {
                    if dx == 0 && dy < 0 {
                        continue;
                    }
                    let (Some(i), Some(j)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                    else {
                        continue;
                    };
                    let Some(there) = seen.get(&(i, j)) else {
                        continue;
                    };
                    for &a in here {
                        for &b in there {
                            if a != b {
                                self.councils.contacts.insert(pair(a, b));
                            }
                        }
                    }
                }
            }
        }
    }

    pub(super) fn consider_muster(
        &mut self,
        a: usize,
        b: usize,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Option<(u32, u32, DisputeCause)> {
        let (l, r) = (self.towns[a], self.towns[b]);
        let key = pair(l.id, r.id);
        if self.same_house(l, r)
            || self
                .councils
                .cooldown
                .get(&key)
                .is_some_and(|&t| t > self.tick)
        {
            return None;
        }
        // Rival claims on productive land grow with the actual built radius.
        let d = distance((l.x, l.y), (r.x, r.y));
        let reach = u32::from(l.radius) + u32::from(r.radius) + 1;
        if d > reach {
            return None;
        }
        let overlap = self.fields().iter().any(|f| {
            let other = if f.town == l.id {
                r
            } else if f.town == r.id {
                l
            } else {
                return false;
            };
            distance((f.x, f.y), (other.x, other.y)) <= u32::from(other.radius) + 1
        });
        let competing = overlap || (d < reach && (l.hungry_ticks > 0 || r.hungry_ticks > 0));
        let claim = self.councils.claims.entry(key).or_default();
        if !competing {
            *claim = claim.saturating_sub(2);
            return None;
        }
        *claim = claim.saturating_add(1);
        let duration = *claim;
        let trade = self.events.iter().rev().any(|e| {
            e.kind == EventKind::Trade
                && pair(e.town, e.other) == key
                && self.tick.saturating_sub(e.tick) < 64
        });
        for (i, j) in [(a, b), (b, a)] {
            let cost = if trade {
                0
            } else if self.towns[i].hungry_ticks > 0 {
                7
            } else {
                4
            };
            self.grievances[i][j] = self.grievances[i][j]
                .saturating_add(cost)
                .min(MAX_GRIEVANCE);
        }
        if duration < 3
            || trade
            || self.councils.armies.iter().any(|army| {
                [army.origin, army.target]
                    .iter()
                    .any(|&id| id == l.id || id == r.id)
            })
        {
            return None;
        }
        let mut options = [(a, b), (b, a)];
        options.sort_by_key(|&(i, j)| {
            std::cmp::Reverse((
                self.grievances[i][j],
                self.towns[i].residents,
                self.towns[i].food,
            ))
        });
        for (i, j) in options {
            let (t, other) = (self.towns[i], self.towns[j]);
            let pressure = t.culture.territorial_pressure();
            if self.grievances[i][j] < pressure.grievance_trigger
                || t.residents < 8
                || other.residents < 3
                || u16::from(t.residents) * 2 < u16::from(other.residents)
            {
                continue;
            }
            let Some(ruler) = self.leader(t.id).map(|v| v.worker_id) else {
                continue;
            };
            let mut ready: Vec<_> = self
                .workers
                .iter()
                .filter(|w| {
                    w.town == t.id
                        && w.hp >= 70
                        && w.id != ruler
                        && !self.worker_away(w.id)
                        && !self.is_hauling(w.id)
                })
                .collect();
            ready.sort_by_key(|w| (w.job != Job::Patrol, distance((w.x, w.y), (t.x, t.y)), w.id));
            let roster: Vec<_> = ready
                .into_iter()
                .take(usize::from(t.residents) / 4)
                .map(|w| w.id)
                .collect();
            if roster.len() < 2 {
                continue;
            }
            let objective = (other.x, other.y);
            let Some(route) = route(
                self.side,
                (t.x, t.y),
                objective,
                t.culture.traits(),
                terrain,
            ) else {
                continue;
            };
            let food = roster.len() as u16 * (4 + (route.len() as u16 + 3) / 4);
            if t.food < food + u16::from(t.residents) * 2 {
                continue;
            }
            let cause = if t.hungry_ticks > 0 {
                DisputeCause::SupplyShortage
            } else {
                DisputeCause::ContestedBorder
            };
            self.towns[i].food -= food;
            for (n, &id) in roster.iter().enumerate() {
                self.councils.roles.insert(id, (other.id, n == 0));
            }
            self.councils.orders += 1;
            self.councils.armies.push(Campaign {
                origin: t.id,
                target: other.id,
                ruler,
                objective,
                cause,
                ordered: self.tick,
                phase: CampaignPhase::Muster,
                mustered: roster.len(),
                roster,
                food,
                first_contact: None,
                route,
                cursor: 0,
                stalled: 0,
            });
            return Some((t.id, other.id, cause));
        }
        None
    }
}

impl Civilizations {
    pub(super) fn march_campaigns(&mut self, terrain: &impl Fn(u16, u16) -> Option<EntropyCell>) {
        if self.councils.armies.is_empty() {
            return;
        }
        // Worker IDs only append and retire in order. Look up just the
        // mustered ranks, reusing their aligned indices for each army.
        let mut ranks = Vec::new();
        let mut walking = frontier::Walking::default();
        let mut remaining = Vec::with_capacity(self.councils.armies.len());
        self.councils.roles.clear();
        for mut army in std::mem::take(&mut self.councils.armies) {
            let key = pair(army.origin, army.target);
            let home = self.towns[army.origin as usize - 1];
            let enemy = self.towns[army.target as usize - 1];
            ranks.clear();
            army.roster.retain(|id| {
                let Ok(i) = self.workers.binary_search_by_key(id, |w| w.id) else {
                    return false;
                };
                if self.workers[i].hp == 0 {
                    return false;
                }
                ranks.push(i);
                true
            });
            let strength = army.roster.len();
            let age = self.tick - army.ordered;
            if age % 8 == 0 {
                army.food = army.food.saturating_sub(strength as u16);
            }
            let reserve = strength * (1 + (army.cursor + 3) / 4);
            let fighting = self.relation(army.origin, army.target) == Some(Relation::War);
            if army.phase != CampaignPhase::Return
                && (!fighting
                    || enemy.residents == 0
                    || strength * 2 <= army.mustered
                    || usize::from(army.food) <= reserve
                    || army.stalled >= 12
                    || army
                        .first_contact
                        .is_some_and(|tick| self.tick - tick >= 24))
            {
                if fighting
                    && enemy.residents > 0
                    && home.residents > 0
                    && self
                        .decree(army.origin, army.target, Decree::Truce)
                        .is_err()
                {
                    // A recent decree may still be cooling down. An army
                    // cannot continue a siege solely because of this.
                    let (i, j) = (army.origin as usize - 1, army.target as usize - 1);
                    self.relations[i][j] = Relation::Neutral;
                    self.relations[j][i] = Relation::Neutral;
                    self.dispute_causes[i][j] = None;
                    self.dispute_causes[j][i] = None;
                    self.remember(army.origin, army.target, EventKind::Truce, 0);
                }
                self.councils.claims.remove(&key);
                self.councils.cooldown.insert(key, self.tick + 128);
                army.phase = CampaignPhase::Return;
                army.stalled = 0;
            }
            let returning = army.phase == CampaignPhase::Return;
            let mut arrived = 0;
            let mut moving = false;
            for (rank, &i) in ranks.iter().enumerate() {
                let w = &mut self.workers[i];
                w.job = Job::Patrol;
                let here = (w.x, w.y);
                // One tile per step. Files trail the standard on the road
                // and fan out at the objective, keeping the hall in reach.
                let slot = match army.phase {
                    CampaignPhase::Muster => 0,
                    CampaignPhase::March => army.cursor.saturating_sub(rank / 2),
                    CampaignPhase::Hold => army.route.len() - 1,
                    CampaignPhase::Return => army.cursor,
                };
                let mut goal = army.route[slot];
                if rank > 0 && army.phase != CampaignPhase::Return {
                    let (dx, dy) = [(0i16, 1i16), (1, 0), (0, -1), (-1, 0)][(rank - 1) % 4];
                    if let (Some(x), Some(y)) =
                        (goal.0.checked_add_signed(dx), goal.1.checked_add_signed(dy))
                    {
                        if x < self.side
                            && y < self.side
                            && terrain(x, y).is_some_and(|c| {
                                safe(&c, home.culture.traits()) && !c.is_pillar && c.ice_mu == 0
                            })
                        {
                            goal = (x, y);
                        }
                    }
                }
                if let Some((x, y)) = walking.move_to(self.side, home, here, goal, terrain) {
                    w.x = x;
                    w.y = y;
                    moving = true;
                }
                if distance((w.x, w.y), goal) <= u32::from(rank > 0) {
                    arrived += 1;
                }
            }
            if strength == 0
                || (returning && (army.stalled >= 16 || army.cursor == 0 && arrived == strength))
            {
                if strength > 0 && army.cursor == 0 && arrived == strength {
                    let store = &mut self.towns[army.origin as usize - 1].food;
                    *store = store.saturating_add(army.food).min(frontier::PANTRY);
                }
                self.councils.finishes += 1;
                continue;
            }
            if arrived * 2 >= strength && age % 2 == 0 {
                match army.phase {
                    CampaignPhase::Muster if age >= 4 => army.phase = CampaignPhase::March,
                    CampaignPhase::March if army.cursor + 1 < army.route.len() => army.cursor += 1,
                    CampaignPhase::March => army.phase = CampaignPhase::Hold,
                    CampaignPhase::Return => army.cursor = army.cursor.saturating_sub(1),
                    _ => {}
                }
                army.stalled = 0;
            } else if !moving || returning {
                army.stalled = army.stalled.saturating_add(1);
            }
            for (rank, &id) in army.roster.iter().enumerate() {
                self.councils.roles.insert(id, (army.target, rank == 0));
            }
            remaining.push(army);
        }
        self.councils.armies = remaining;
    }
}

// Breadth-first search supplies a deterministic route certificate. No
// diagonal movement and no crossing fire, deep water or a lava bed.
fn route(
    side: u16,
    start: Tile,
    end: Tile,
    traits: Traits,
    terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Option<Vec<Tile>> {
    if start.0 >= side || start.1 >= side || end.0 >= side || end.1 >= side {
        return None;
    }
    // One predecessor byte per tile. Direction order, queue order and
    // termination at the 1,024th discovery must match older ABJF battles.
    const STEPS: [(i16, i16); 4] = [(1, 0), (0, 1), (-1, 0), (0, -1)];
    let width = usize::from(side);
    let index = |p: Tile| usize::from(p.1) * width + usize::from(p.0);
    let mut parent = vec![0u8; width * width];
    let mut open = Vec::with_capacity(128);
    open.push(start);
    parent[index(start)] = 5;
    let mut cursor = 0;
    while cursor < open.len() {
        let p = open[cursor];
        cursor += 1;
        if p == end {
            let mut at = p;
            let mut back = vec![p];
            while at != start {
                let (dx, dy) = STEPS[usize::from(parent[index(at)] - 1)];
                at = (at.0.checked_add_signed(-dx)?, at.1.checked_add_signed(-dy)?);
                back.push(at);
            }
            back.reverse();
            return Some(back);
        }
        if open.len() >= 1024 {
            break;
        }
        for (k, (dx, dy)) in STEPS.into_iter().enumerate() {
            let (Some(x), Some(y)) = (p.0.checked_add_signed(dx), p.1.checked_add_signed(dy))
            else {
                continue;
            };
            if x >= side
                || y >= side
                || parent[index((x, y))] != 0
                || !terrain(x, y).is_some_and(|c| safe(&c, traits) && !c.is_pillar && c.ice_mu == 0)
            {
                continue;
            }
            parent[index((x, y))] = k as u8 + 1;
            open.push((x, y));
        }
    }
    None
}

#[cfg(test)]
#[path = "campaign_route_tests.rs"]
mod route_tests;

impl Councils {
    pub(super) fn hash(&self, mut mix: impl FnMut(u64)) {
        mix(self.peaceful as u64);
        mix(self.orders);
        for &n in &self.totals { mix(n as u64); }
        mix(self.finishes);
        for &(a, b) in &self.contacts {
            mix(a.into());
            mix(b.into());
        }
        for (&(a, b), &n) in &self.claims {
            mix(a.into());
            mix(b.into());
            mix(n.into());
        }
        for (&(a, b), &tick) in &self.cooldown {
            mix(a.into());
            mix(b.into());
            mix(tick);
        }
        for army in &self.armies {
            mix(army.origin.into());
            mix(army.target.into());
            mix(army.ruler.into());
            mix(army.ordered);
            mix(army.cause as u64);
            mix(army.phase as u64);
            mix(army.food.into());
            mix(army.cursor as u64);
            mix(army.first_contact.unwrap_or(0));
            mix(army.mustered as u64);
            mix(army.stalled.into());
            for &member in &army.roster {
                mix(member.into());
            }
            for &(x, y) in &army.route {
                mix((u64::from(x) << 16) | u64::from(y));
            }
        }
    }
}
