//! Native civic migration custody, intended as a child of civilizations.
//! Native tick consumes one explicit charter; journal/UI are separate.
//! Integration must hook away/port checks in *both* directions before activation.
use super::{distance, safe, Civilizations, EventKind, Relation, Tile, Town, MAX_STOCK};
use crate::migrant_route::Charter;
use crate::migrant_route::{Action, MigrantRoute, Phase, RouteError, WorkerAt};
use eidolith::entropy::EntropyCell;

#[path = "civilizations/frozen_migration.rs"]
mod frozen_migration;

pub const MIGRATION_FOOD: u16 = 8;
pub const MIGRATION_WOOD: u16 = 4;
type TerrainCell = Option<EntropyCell>;

#[derive(Debug, Eq, PartialEq)]
pub enum MigrationError {
    Busy,
    Sponsor,
    Worker,
    Site,
    Funds,
    Clock,
    Capacity,
    Occupied,
    Farmhand,
    RecallUnavailable,
    Route(RouteError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Outcome {
    Advanced(Tile),
    Waiting,
    Returning,
    Held,
    Founded { town: u32, worker: u32 },
    Refunded { town: u32, worker: u32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MigrationPhase {
    Outbound,
    RecallRequested,
    Returning,
    Held,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MigrationStatus {
    pub lease_id: u32,
    pub worker_id: u32,
    pub town_id: u32,
    pub origin: Tile,
    pub destination: Tile,
    pub position: Option<Tile>,
    pub phase: MigrationPhase,
}

/// Fixed typed fields; no copies of the worker or native brain, no process
/// clock and no mutable public credits. A future codec must bind the exact
/// staged original worker & route, not just parse this shape.
#[derive(Debug)]
pub(super) struct Lease {
    pub id: u32,
    pub route: MigrantRoute,
    pub launched_at: u64,
    pub last_tick: u64,
    pub food: u16,
    pub wood: u16,
    quarantined: bool,
    recalled: bool,
    waiting_or_held: bool,
}

#[derive(Debug)]
pub(super) struct MigrationCustody {
    next: u32,
    active: Option<Lease>,
    // Held in immutable admission order. The oldest contract stays the
    // default selection for clients that can only display one expedition.
    additional: Vec<Lease>,
    last_terminal: Option<(u32, u64, Outcome)>,
}

impl Default for MigrationCustody {
    fn default() -> Self {
        Self {
            next: 1,
            active: None,
            additional: Vec::new(),
            last_terminal: None,
        }
    }
}

fn route_ground(cell: &EntropyCell, parent: Town) -> bool {
    !cell.is_pillar && cell.ice_mu == 0 && safe(cell, parent.culture.traits())
}

fn edge_ok(parent: Town, from: Tile, to: Tile, terrain: &impl Fn(u16, u16) -> TerrainCell) -> bool {
    if distance(from, to) != 1 {
        return false;
    }
    terrain(from.0, from.1)
        .zip(terrain(to.0, to.1))
        .is_some_and(|(a, b)| {
            route_ground(&a, parent)
                && route_ground(&b, parent)
                && a.elevation_cm.abs_diff(b.elevation_cm) <= crate::settlers::MAX_SLOPE_CM
        })
}

fn peaceful_and_fed(civ: &Civilizations, parent: Town) -> bool {
    parent.residents >= 4
        && parent.hungry_ticks == 0
        && parent.food >= u16::from(parent.residents) * 2
        && !civ.towns.iter().any(|town| {
            town.id != parent.id
                && town.residents > 0
                && civ.relation(parent.id, town.id) == Some(Relation::War)
        })
}

/// Unpaid council movement only. Recompute on native cells, and never treat
/// an off-center resident as already present at the charter's origin.
pub(super) fn rendezvous_step(
    civ: &Civilizations,
    source: u32,
    worker: u32,
    terrain: impl Fn(u16, u16) -> TerrainCell,
) -> Option<Tile> {
    use std::collections::{BTreeSet, VecDeque};
    const RANGE: u32 = 6;
    let town = civ.towns[civ.index(source)?];
    let home = (town.x, town.y);
    let actor = civ
        .workers
        .iter()
        .find(|w| w.id == worker && w.town == source && w.hp >= 70)?;
    let leader = civ.leader(source)?;
    if (!civ.is_frontier() && civ.migration.active().is_some())
        || civ.migration.away_from(source).is_some()
        || actor.id == leader.worker_id
        || civ.cortex.stable_id(actor.brain) != Ok(u64::from(worker))
        || civ.worker_away(worker)
        || civ.is_hauling(worker)
        || other_transport(civ, source, worker)
        || !peaceful_and_fed(civ, town)
        || town.food < MIGRATION_FOOD + u16::from(town.residents) * 2
        || town.wood < MIGRATION_WOOD
    {
        return None;
    }
    let start = (actor.x, actor.y);
    let good = |p: Tile| {
        p.0 < civ.side
            && p.1 < civ.side
            && distance(home, p) <= RANGE
            && terrain(p.0, p.1).is_some_and(|c| route_ground(&c, town))
    };
    if !good(start) || !good(home) {
        return None;
    }
    if start == home {
        return Some(home);
    }
    // A radius-six diamond has at most 85 cells. Fixed neighbor order makes
    // tied paths deterministic; hop count never exceeds the six-tick window.
    let mut visited = BTreeSet::from([start]);
    let mut queue = VecDeque::from([(start, start, 0u8)]);
    while let Some((at, first, depth)) = queue.pop_front() {
        if u32::from(depth) == RANGE {
            continue;
        }
        for (dx, dy) in [(1i16, 0i16), (0, 1), (-1, 0), (0, -1)] {
            let (Some(x), Some(y)) = (at.0.checked_add_signed(dx), at.1.checked_add_signed(dy))
            else {
                continue;
            };
            let next = (x, y);
            if visited.contains(&next)
                || x >= civ.side
                || y >= civ.side
                || distance(home, next) > RANGE
                || !edge_ok(town, at, next, &terrain)
            {
                continue;
            }
            visited.insert(next);
            let first = if at == start { next } else { first };
            if next == home {
                return Some(first);
            }
            queue.push_back((next, first, depth + 1));
        }
    }
    None
}

fn eligible_site(
    civ: &Civilizations,
    parent: Town,
    at: Tile,
    worker: u32,
    terrain: &impl Fn(u16, u16) -> TerrainCell,
) -> bool {
    civ.can_found_at(at)
        && at.0 < civ.side
        && at.1 < civ.side
        && civ.owner_at(at.0, at.1).is_none()
        && !civ
            .workers
            .iter()
            .any(|w| w.hp > 0 && w.id != worker && (w.x, w.y) == at)
        && civ
            .towns
            .iter()
            .all(|town| distance((town.x, town.y), at) >= 6)
        && terrain(at.0, at.1).is_some_and(|cell| route_ground(&cell, parent))
}

fn other_transport(civ: &Civilizations, source: u32, worker: u32) -> bool {
    // Never call the eventual aggregate worker_away here: it will include
    // this exact lease. Other systems must reciprocally consult this owner.
    civ.voyages
        .iter()
        .any(|v| v.origin == source || v.destination == source || v.passenger == worker)
        || civ.land_caravans.ports_busy(source, source)
        || civ.land_caravans.crew_is_away(worker)
}

impl MigrationCustody {
    pub(super) fn active(&self) -> Option<&Lease> {
        self.active.as_ref()
    }

    pub(super) fn has_history(&self) -> bool {
        self.next != 1
    }

    pub(super) fn worker_away(&self, worker: u32) -> bool {
        self.leases().any(|a| a.route.charter().worker == worker)
    }

    fn leases(&self) -> impl Iterator<Item=&Lease> {
        self.active.iter().chain(self.additional.iter())
    }

    pub(super) fn away_from(&self, town: u32) -> Option<u32> {
        self.leases().map(|a|a.route.charter()).find(|ch|ch.source == town).map(|ch|ch.worker)
    }

    pub(super) fn status(&self, civ: &Civilizations) -> Option<MigrationStatus> {
        self.all(civ).next()
    }

    pub(super) fn all<'a>(&'a self, civ:&'a Civilizations) -> impl Iterator<Item=MigrationStatus>+'a {
        self.leases().map(move |lease| Self::describe(civ,lease))
    }

    fn describe(civ:&Civilizations,lease:&Lease)->MigrationStatus {
        let ch = lease.route.charter();
        let position = civ
            .workers
            .iter()
            .find(|w| {
                w.id == ch.worker
                    && w.town == ch.source
                    && w.hp > 0
                    && civ.cortex.stable_id(w.brain) == Ok(u64::from(w.id))
            })
            .map(|w| (w.x, w.y));
        let phase = if lease.quarantined || position != Some(lease.route.position()) {
            MigrationPhase::Held
        } else if lease.recalled && lease.route.phase() == Phase::Outbound {
            MigrationPhase::RecallRequested
        } else if lease.waiting_or_held {
            MigrationPhase::Held
        } else if lease.route.phase() == Phase::Returning {
            MigrationPhase::Returning
        } else {
            MigrationPhase::Outbound
        };
        MigrationStatus {
            lease_id: lease.id,
            worker_id: ch.worker,
            town_id: ch.source,
            origin: ch.origin,
            destination: ch.destination,
            position,
            phase,
        }
    }

    pub(super) fn preflight(
        &self,
        civ: &Civilizations,
        charter: Charter,
        terrain: impl Fn(u16, u16) -> TerrainCell,
    ) -> Result<(u32, usize, MigrantRoute), MigrationError> {
        use MigrationError::*;
        if (!civ.is_frontier() && self.active().is_some())
            || self.leases().any(|lease|{
                let other=lease.route.charter();
                other.source==charter.source || other.worker==charter.worker
                    || distance(other.destination,charter.destination)<6
            })
            || civ.campaign_role(charter.worker).is_some()
            || other_transport(civ, charter.source, charter.worker) {
            return Err(Busy);
        }
        let id = self.next;
        let next = id.checked_add(1).ok_or(Capacity)?;
        let src = civ.index(charter.source).ok_or(Sponsor)?;
        let parent = civ.towns[src];
        if charter.origin != (parent.x, parent.y) || !peaceful_and_fed(civ, parent) {
            return Err(Sponsor);
        }
        if parent.food < MIGRATION_FOOD + u16::from(parent.residents) * 2
            || parent.wood < MIGRATION_WOOD
        {
            return Err(Funds);
        }
        let worker = civ
            .workers
            .iter()
            .find(|w| {
                w.id == charter.worker
                    && w.town == parent.id
                    && w.hp >= 70
                    && !civ.is_hauling(w.id)
                    && civ.leader(parent.id).is_some_and(|l| l.worker_id != w.id)
                    && civ.cortex.stable_id(w.brain) == Ok(u64::from(w.id))
            })
            .ok_or(Worker)?;
        let parent = Town { culture: civ.settler_culture(parent, worker.id), ..parent };
        if !eligible_site(civ, parent, charter.destination, charter.worker, &terrain) {
            return Err(Site);
        }
        let route = MigrantRoute::new(
            civ.side,
            charter,
            WorkerAt {
                worker: worker.id,
                tile: (worker.x, worker.y),
            },
            |a, b| edge_ok(parent, a, b, &terrain),
        )
        .map_err(Route)?;
        Ok((next, src, route))
    }

    pub(super) fn admit(
        &mut self,
        civ: &mut Civilizations,
        charter: Charter,
        terrain: impl Fn(u16, u16) -> TerrainCell,
    ) -> Result<u32, MigrationError> {
        let (next, src, route) = self.preflight(civ, charter, terrain)?;
        if self.active.is_some() {
            self.additional.try_reserve(1).map_err(|_|MigrationError::Capacity)?;
        }
        let id = self.next;
        // The entire route and sole native worker/transport have been proven.
        // No fallible operation follows this debit.
        civ.towns[src].food -= MIGRATION_FOOD;
        civ.towns[src].wood -= MIGRATION_WOOD;
        self.next = next;
        let admitted=Lease {
            id,
            route,
            launched_at: civ.tick,
            last_tick: civ.tick,
            food: MIGRATION_FOOD,
            wood: MIGRATION_WOOD,
            quarantined: false,
            recalled: false,
            waiting_or_held: false,
        };
        if self.active.is_none(){self.active=Some(admitted);}else{self.additional.push(admitted);}
        Ok(id)
    }

    pub(super) fn recall(&mut self, id: u32) -> Result<(), MigrationError> {
        let lease = self
            .active
            .iter_mut()
            .chain(self.additional.iter_mut())
            .find(|lease| {
                lease.id == id
                    && !lease.recalled
                    && !lease.quarantined
                    && lease.route.phase() == Phase::Outbound
            })
            .ok_or(MigrationError::RecallUnavailable)?;
        lease.recalled = true;
        Ok(())
    }

    pub(super) fn step_total(
        &mut self,
        civ: &mut Civilizations,
        terrain: impl Fn(u16, u16) -> TerrainCell,
        districts: Option<&crate::dominion::Plan>,
    ) {
        self.step_one(civ,&terrain,districts);
        if self.additional.is_empty(){return;}
        // Serialize competing handoffs. Reserve the destination again in
        // step() after each earlier settlement changes ownership.
        let mut oldest=self.active.take();
        let mut later=Vec::with_capacity(self.additional.len());
        for lease in std::mem::take(&mut self.additional) {
            self.active=Some(lease);
            self.step_one(civ,&terrain,districts);
            if let Some(survivor)=self.active.take() {
                if oldest.is_none(){oldest=Some(survivor);}else{later.push(survivor);}
            }
        }
        self.active=oldest;
        self.additional=later;
    }

    fn step_one(
        &mut self,
        civ: &mut Civilizations,
        terrain: impl Fn(u16,u16) -> TerrainCell,
        districts: Option<&crate::dominion::Plan>,
    ) {
        let Some(active) = self.active.as_mut() else {
            return;
        };
        let now = civ.tick;
        if now <= active.last_tick {
            return; // duplicate/older caller: no effects and no new history
        }
        if active.quarantined || active.last_tick.checked_add(1) != Some(now) {
            active.quarantined = true;
            active.last_tick = now;
            return;
        }
        let id = active.id;
        // A new border during the journey must trigger an actual return
        // trip and the usual escrow checks, never a free teleport or refund.
        let site = active.route.charter().destination;
        let recalled = active.recalled || (active.route.position() == site
            && districts.is_some_and(|plan| !plan.allows(0, site)));
        match self.step(civ, recalled, terrain) {
            Ok(finalized @ (Outcome::Founded { .. } | Outcome::Refunded { .. })) => {
                self.last_terminal = Some((id, now, finalized));
            }
            Ok(observed) => {
                if let Some(active) = self.active.as_mut() {
                    active.waiting_or_held = matches!(observed, Outcome::Waiting | Outcome::Held);
                }
            }
            Err(_) => {
                // The fallible route/identity checks cannot have committed
                // motion or effects before rejection. Keep custody and never
                // propagate a failed result into an already-advanced World.
                if let Some(active) = self.active.as_mut() {
                    active.last_tick = now;
                    active.quarantined = true;
                }
            }
        }
    }

    pub(super) fn canonical(&self) -> Option<Vec<u8>> {
        if !self.has_history() {
            return None;
        }
        let mut out = b"MIG0".to_vec();
        out.extend(self.next.to_le_bytes());
        out.push(u8::from(self.active.is_some()));
        if !self.additional.is_empty(){
            out.extend(b"PAR1");
            out.extend((self.additional.len() as u32).to_le_bytes());
        }
        for active in self.leases() {
            let route = &active.route;
            let ch = route.charter();
            for value in [active.id, ch.source, ch.worker] {
                out.extend(value.to_le_bytes());
            }
            for value in [active.launched_at, active.last_tick] {
                out.extend(value.to_le_bytes());
            }
            for value in [active.food, active.wood] {
                out.extend(value.to_le_bytes());
            }
            let (cursor, waiting, revision) = route.state_counters();
            out.extend([
                cursor as u8,
                waiting,
                if route.phase() == Phase::Outbound {
                    0
                } else {
                    1
                },
                u8::from(active.quarantined),
                u8::from(active.recalled),
                u8::from(active.waiting_or_held),
                route.path().len() as u8,
            ]);
            out.extend(revision.to_le_bytes());
            for &(x, y) in route.path() {
                out.extend(x.to_le_bytes());
                out.extend(y.to_le_bytes());
            }
        }
        out.push(u8::from(self.last_terminal.is_some()));
        if let Some((id, tick, finalized)) = self.last_terminal {
            let (tag, town, worker) = match finalized {
                Outcome::Founded { town, worker } => (1, town, worker),
                Outcome::Refunded { town, worker } => (2, town, worker),
                _ => unreachable!("private terminal path writes only true finalization"),
            };
            out.extend(id.to_le_bytes());
            out.extend(tick.to_le_bytes());
            out.push(tag);
            out.extend(town.to_le_bytes());
            out.extend(worker.to_le_bytes());
        }
        Some(out)
    }

    pub(super) fn step(
        &mut self,
        civ: &mut Civilizations,
        recalled: bool,
        terrain: impl Fn(u16, u16) -> TerrainCell,
    ) -> Result<Outcome, MigrationError> {
        use MigrationError::*;
        let lease = self.active.as_mut().ok_or(Worker)?;
        if lease.last_tick.checked_add(1) != Some(civ.tick) {
            return Err(Clock);
        }
        let ch = lease.route.charter();
        let src = civ.index(ch.source).ok_or(Sponsor)?;
        let home = civ.towns[src];
        let Some(i) = civ.workers.iter().position(|w| {
            w.id == ch.worker
                && w.town == home.id
                && w.hp > 0
                && civ.cortex.stable_id(w.brain) == Ok(u64::from(w.id))
        }) else {
            // Explicitly keep escrow. No replacement, unearned goods, or
            // fabricated removal; a wider loss policy is intentionally absent.
            lease.last_tick = civ.tick;
            return Ok(Outcome::Held);
        };
        if other_transport(civ, ch.source, ch.worker) {
            return Err(Busy);
        }
        let w = civ.workers[i];
        let who = WorkerAt {
            worker: w.id,
            tile: (w.x, w.y),
        };
        let home = Town { culture: civ.settler_culture(home, w.id), ..home };
        let eligible = peaceful_and_fed(civ, home)
            && w.hp >= 70
            && civ.leader(home.id).is_some_and(|l| l.worker_id != w.id)
            && eligible_site(civ, home, ch.destination, ch.worker, &terrain);
        let pantry = if civ.is_frontier(){super::frontier::PANTRY}else{MAX_STOCK};
        let origin_ok = home.residents > 0
            && home.food <= pantry - lease.food
            && home.wood <= MAX_STOCK - lease.wood
            && terrain(ch.origin.0, ch.origin.1).is_some_and(|c| route_ground(&c, home));
        let proposal = lease
            .route
            .plan(who, eligible, origin_ok, recalled, |a, b| {
                edge_ok(home, a, b, &terrain)
            })
            .map_err(Route)?;
        let outcome = match proposal.action() {
            Action::Move { to, .. } => {
                // Local observation is fallible: stage it before live motion.
                lease
                    .route
                    .observe(proposal, WorkerAt { tile: to, ..who })
                    .map_err(Route)?;
                (civ.workers[i].x, civ.workers[i].y) = to;
                Outcome::Advanced(to)
            }
            Action::AtDestination => {
                // A fresh terrain/site/identity preflight happened above in
                // this same owner tick. Reserve fallible town capacity first.
                if civ.towns.try_reserve(1).is_err() {
                    lease.last_tick = civ.tick;
                    return Ok(Outcome::Held);
                }
                let id = civ.towns.len() as u32 + 1;
                civ.change_population(src,false);
                civ.workers[i].town = id;
                civ.towns.push(Town {
                    id,
                    culture: home.culture,
                    x: who.tile.0,
                    y: who.tile.1,
                    food: lease.food,
                    wood: lease.wood,
                    stone: 0,
                    houses: 1,
                    residents: 1,
                    radius: 3,
                    hungry_ticks: 0,
                });
                civ.register_hall(Some(w.id));
                if let Some(h) = &mut civ.heritage {
                    h.colony(civ.towns[src], id, home.culture);
                }
                civ.remember(id, home.id, EventKind::Founded, 1);
                if civ.is_frontier(){civ.report_founding(home.id,id);}
                if let Some(book) = &mut civ.households {
                    book.remember(civ.tick, id, crate::kinship::FamilyChange::Founded {
                        resident: w.id,
                        from: home.id,
                    });
                }
                self.active = None;
                // Integration must detach this custody owner or release it
                // before updating leader to avoid away exclusions.
                civ.update_leader(civ.towns.len() - 1);
                return Ok(Outcome::Founded {
                    town: id,
                    worker: w.id,
                });
            }
            Action::AtOrigin => {
                civ.towns[src].food += lease.food;
                civ.towns[src].wood += lease.wood;
                self.active = None;
                return Ok(Outcome::Refunded {
                    town: home.id,
                    worker: w.id,
                });
            }
            action => {
                lease.route.observe(proposal, who).map_err(Route)?;
                match action {
                    Action::Wait => Outcome::Waiting,
                    Action::TurnBack => Outcome::Returning,
                    _ => Outcome::Held,
                }
            }
        };
        lease.last_tick = civ.tick;
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith::entropy::EntropyMaterial;

    fn dry(x: u16, y: u16) -> TerrainCell {
        (y == 10 && (10..=16).contains(&x)).then_some(EntropyCell {
            material: EntropyMaterial::Soil,
            elevation_cm: 30,
            ..Default::default()
        })
    }
    fn provisioned() -> (Civilizations, Charter) {
        let mut c = Civilizations::new(41, 32);
        let culture = super::super::Culture::Verdant;
        assert_eq!(c.found(culture, 10, 10, dry), Some(1));
        // Exact extra native worker from the fixture; no generated spare
        // identity is allocated by the migration itself.
        let worker = c.add_worker(1, culture, (10, 10)).unwrap();
        c.towns[0].residents += 1;
        (
            c,
            Charter {
                source: 1,
                worker,
                origin: (10, 10),
                destination: (16, 10),
            },
        )
    }

    #[test]
    fn two_frontier_charters_move_independently_and_only_one_is_recalled() {
        use super::super::Culture;
        let field=|_,_|dry(10,10);
        let mut c=Civilizations::new_with_frontier(41,64,crate::Ruleset::V020,true);
        for y in [10,30] {c.found(Culture::Verdant,10,y,field).unwrap();}
        let mut ids=vec![];
        for (town,y) in [(1,10),(2,30)]{
            let worker=c.workers.iter().find(|w|w.town==town && w.id!=c.leader(town).unwrap().worker_id).unwrap().id;
            let id=c.launch_migration(town,worker,(16,y),field).unwrap();
            assert!(c.worker_away(worker));
            ids.push((id,worker));
        }
        assert_eq!(c.expeditions().count(),2);
        let before=c.canonical_migration().unwrap();
        assert!(c.launch_migration(2,ids[1].1,(20,30),field).is_err());
        assert_eq!(before,c.canonical_migration().unwrap());
        c.step(1,field);
        assert!(c.expeditions().all(|m|m.position.map(|p|p.0)==Some(11)));
        c.recall_migration(ids[1].0).unwrap();
        for tick in 2..=7 {c.step(tick,field);}
        assert_eq!(c.towns.len(),3);
        assert_eq!(c.expeditions().count(),0);
        assert_eq!(c.address(ids[0].1).unwrap().town,3);
        assert_eq!(c.address(ids[1].1).unwrap().town,2);
        assert_eq!(c.workers.len(),10);
    }

    #[test]
    fn unpaid_council_walk_reuses_native_edges_and_holds_at_home_without_a_lease() {
        use super::super::CivicWorkOrder;
        let (mut civic, charter) = provisioned();
        let worker = charter.worker;
        let leader = civic.leader(charter.source).unwrap().worker_id;
        assert_ne!(worker, leader);
        // Component fixture starts an existing resident three legal squares
        // away. Only the actual production civic tick commits home steps.
        civic.workers.iter_mut().find(|w| w.id == worker).unwrap().x = 13;
        let stores = civic.towns[0];
        let blocked = |x, y| {
            dry(x, y).map(|mut c| {
                if x == 11 {
                    c.ice_mu = 120;
                }
                c
            })
        };
        assert_eq!(
            rendezvous_step(&civic, charter.source, worker, blocked),
            None
        );
        assert_eq!(rendezvous_step(&civic, charter.source, leader, dry), None);
        assert_eq!(
            rendezvous_step(&civic, charter.source, worker, dry),
            Some((12, 10))
        );
        for (tick, expected) in [(1, 12), (2, 11), (3, 10), (4, 10)] {
            civic.step_with_farmhands(
                tick,
                dry,
                |_| crate::industry::Equipment::default(),
                |_, _, _, _| 0,
                |_, _| {},
                None,
                |town, id| {
                    (town == charter.source && id == worker)
                        .then_some(CivicWorkOrder::CouncilRendezvous)
                },
            );
            let a = civic.workers.iter().find(|w| w.id == worker).unwrap();
            assert_eq!((a.x, a.y, a.town), (expected, 10, charter.source));
            assert!(!civic.worker_away(worker));
            assert!(civic.migration_status().is_none());
            let t = civic.towns[0];
            assert_eq!(
                (t.food, t.wood, t.residents),
                (stores.food, stores.wood, stores.residents)
            );
        }
    }

    #[test]
    fn real_native_worker_carries_exact_kit_into_daughter_without_minting() {
        let (mut c, ch) = provisioned();
        let w = *c.workers.last().unwrap();
        let original = c.towns[0];
        let mut owner = MigrationCustody::default();
        let impossible = |x, y| {
            dry(x, y).map(|mut cell| {
                if x == 12 {
                    cell.water_mu = 200;
                }
                cell
            })
        };
        assert_eq!(
            owner.admit(&mut c, ch, impossible),
            Err(MigrationError::Route(RouteError::NoRoute))
        );
        assert_eq!(c.towns[0], original);
        assert!(!owner.has_history());
        assert_eq!(owner.admit(&mut c, ch, dry), Ok(1));
        let controller = owner.active().unwrap();
        assert_eq!((controller.id, controller.launched_at), (1, 0));
        assert_eq!(owner.away_from(1), Some(w.id));
        assert!(owner.worker_away(w.id));
        for x in 11..=16 {
            c.tick += 1; // isolated authority clock, not full civic integration
            assert_eq!(
                owner.step(&mut c, false, dry),
                Ok(Outcome::Advanced((x, 10)))
            );
            assert_eq!(c.workers.last().unwrap().brain, w.brain);
            assert_eq!(c.towns.len(), 1);
        }
        c.tick += 1;
        assert_eq!(
            owner.step(&mut c, false, dry),
            Ok(Outcome::Founded {
                town: 2,
                worker: w.id
            })
        );
        assert!(owner.active().is_none() && owner.has_history());
        assert_eq!(
            c.towns[0].residents + c.towns[1].residents,
            original.residents
        );
        assert_eq!(c.towns[0].food + c.towns[1].food, original.food);
        assert_eq!(c.towns[0].wood + c.towns[1].wood, original.wood);
        assert_eq!(
            (c.towns[1].food, c.towns[1].wood),
            (MIGRATION_FOOD, MIGRATION_WOOD)
        );
        assert_eq!(
            (
                c.workers.last().unwrap().id,
                c.workers.last().unwrap().brain
            ),
            (w.id, w.brain)
        );
        assert_eq!(c.workers.last().unwrap().town, 2);
    }

    #[test]
    fn a_province_taken_in_transit_returns_the_original_worker_and_kit() {
        let (mut c, ch) = provisioned();
        let original = c.towns[0];
        let mut owner = MigrationCustody::default();
        owner.admit(&mut c, ch, dry).unwrap();
        for tick in 1..=6 {
            c.tick = tick;
            owner.step_total(&mut c, dry, None);
        }
        assert_eq!(owner.active().unwrap().route.position(), ch.destination);
        // Supply an actual foreign province map for the isolated handoff.
        let mut neighbor = crate::World::new_dominion(
            9181, crate::Preset::Watershed, 64, true, true,
        ).unwrap();
        neighbor.civilizations.found(super::super::Culture::Verdant, 16, 10, dry).unwrap();
        let plan = crate::dominion::Plan::new(&neighbor).unwrap();
        assert!(!plan.allows(0, ch.destination));
        c.tick = 7;
        owner.step_total(&mut c, dry, Some(&plan));
        assert_eq!(c.towns.len(), 1);
        assert_eq!(c.towns[0].food, original.food - MIGRATION_FOOD);
        assert_eq!(owner.active().unwrap().route.position(), ch.destination);
        for tick in 8..=14 {
            c.tick = tick;
            owner.step_total(&mut c, dry, None);
        }
        assert!(owner.active().is_none());
        assert_eq!(c.towns, vec![original]);
        assert_eq!(c.workers.last().unwrap().id, ch.worker);
        assert_eq!(c.workers.last().unwrap().town, original.id);
    }

    #[test]
    fn flooded_home_cannot_refund_until_worker_physically_returns() {
        let (mut c, ch) = provisioned();
        let original = c.towns[0];
        let mut owner = MigrationCustody::default();
        owner.admit(&mut c, ch, dry).unwrap();
        c.tick = 1;
        assert_eq!(
            owner.step(&mut c, false, dry),
            Ok(Outcome::Advanced((11, 10)))
        );
        c.tick = 2;
        assert_eq!(owner.step(&mut c, true, dry), Ok(Outcome::Returning));
        let flood_home = |x, y| {
            dry(x, y).map(|mut cell| {
                if x == 10 {
                    cell.water_mu = 400;
                }
                cell
            })
        };
        c.tick = 3;
        assert_eq!(owner.step(&mut c, false, flood_home), Ok(Outcome::Held));
        assert_eq!(owner.active().unwrap().route.position(), (11, 10));
        assert_eq!(
            c.towns[0].food + owner.active().unwrap().food,
            original.food
        );
        c.tick = 4;
        assert_eq!(
            owner.step(&mut c, false, dry),
            Ok(Outcome::Advanced((10, 10)))
        );
        assert_eq!(c.towns[0].wood, original.wood - MIGRATION_WOOD);
        c.tick = 5;
        assert_eq!(
            owner.step(&mut c, false, dry),
            Ok(Outcome::Refunded {
                town: 1,
                worker: ch.worker
            })
        );
        assert_eq!(c.towns[0], original);
        assert_eq!(owner.step(&mut c, false, dry), Err(MigrationError::Worker));
        assert_eq!(c.towns.len(), 1);
    }
    #[test]
    fn canonical_empty_has_no_bytes_and_native_tick_holds_inconsistent_actor_atomically() {
        let (mut c, ch) = provisioned();
        assert!(c.canonical_migration().is_none());
        assert!(c.encode_civic_checkpoint().is_ok());
        let mut owner = MigrationCustody::default();
        owner.admit(&mut c, ch, dry).unwrap();
        c.migration = owner;
        assert!(c.encode_civic_checkpoint().is_err());
        assert!(c.worker_away(ch.worker));
        c.step_measured(1, dry, |_| Default::default(), |_, _, _, _| 0);
        // Civic job loop skipped the leased worker: its movement can only
        // have come from the one authoritative migration step.
        assert_eq!(c.migration.active().unwrap().route.position(), (11, 10));
        let w = c.workers.iter().position(|w| w.id == ch.worker).unwrap();
        assert_eq!((c.workers[w].x, c.workers[w].y), (11, 10));
        let paid = c.towns[0];
        c.workers[w].x = 12; // deliberately inconsistent world owner for refusal
        c.step_measured(2, dry, |_| Default::default(), |_, _, _, _| 0);
        let held = c.migration.active().unwrap();
        assert!(held.quarantined);
        assert_eq!(held.route.position(), (11, 10));
        assert_eq!((held.food, held.wood), (MIGRATION_FOOD, MIGRATION_WOOD));
        assert_eq!(c.workers[w].x, 12);
        assert_eq!((c.towns[0].food, c.towns[0].wood), (paid.food, paid.wood));
        let before = c.canonical_migration();
        c.step_measured(2, dry, |_| Default::default(), |_, _, _, _| 0);
        assert_eq!(c.canonical_migration(), before);
    }
}

#[cfg(test)]
#[path = "staged_migrant_terminal.rs"]
mod staged_migrant_terminal;

#[cfg(test)]
#[path = "staged_migrant_active.rs"]
mod staged_migrant_active;
