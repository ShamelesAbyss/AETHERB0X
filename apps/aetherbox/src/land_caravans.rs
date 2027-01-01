//! Explicit physical barter: two timber outbound, two stone on return.
//! Detached owner pending World/journal integration. The host must reserve
//! crew from routine civic work and feeding while this owner has custody.
use super::{safe, Accord, Civilizations, Job, Relation, Tile, Voyage, MAX_STOCK};
use eidolith::entropy::EntropyCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::civilizations::freezer::{fields, variants};

variants!(Cargo {0=>Timber, 1=>Stone});
variants!(CaravanEventKind {
    0=>Launched, 1=>Blocked, 2=>TurningBack, 3=>Exchanged,
    4=>Refunded, 5=>Returned, 6=>CrewUnavailable
});
fields!(CaravanEvent {id, tick, origin, destination, crew, position, kind, cargo, units});
fields!(Caravan {id, origin, destination, crew, position, cargo, returning, route, cursor, blocked, unavailable});
fields!(LandCaravans {next, tick, active, events});

const MAX_ACTIVE: usize = 3;
const MAX_EVENTS: usize = 48;
const MAX_ROUTE: usize = 20;
const MAX_VISITED: usize = 384;
const MAX_SLOPE_CM: u32 = 145;
const PROVISIONS: u16 = 2;
const PARCEL: u16 = 2;
const BLOCK_BEFORE_RETURN: u8 = 3;
type TerrainQuery<'a> = dyn Fn(u16, u16) -> Option<EntropyCell> + 'a;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaravanError {
    MissingTown,
    IncompatibleTowns,
    Busy,
    NoContract,
    NoSupplies,
    NoRoute,
    NoCrew,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cargo {
    Timber,
    Stone,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaravanEventKind {
    Launched,
    Blocked,
    TurningBack,
    Exchanged,
    Refunded,
    Returned,
    CrewUnavailable,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CaravanEvent {
    pub id: u32,
    pub tick: u64,
    pub origin: u32,
    pub destination: u32,
    pub crew: u32,
    pub position: Tile,
    pub kind: CaravanEventKind,
    pub cargo: Cargo,
    /// Parcel size for the typed exchange, refund or return.
    pub units: u16,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Caravan {
    pub id: u32,
    pub origin: u32,
    pub destination: u32,
    pub crew: u32,
    pub position: Tile,
    pub cargo: Cargo,
    pub returning: bool,
    route: Vec<Tile>,
    cursor: usize,
    blocked: u8,
    unavailable: bool,
}
impl Caravan {
    pub fn route(&self) -> &[Tile] {
        &self.route
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    pub fn parcel(&self) -> u16 {
        PARCEL
    }
}

pub struct LandCaravans {
    next: u32,
    tick: u64,
    active: Vec<Caravan>,
    events: VecDeque<CaravanEvent>,
}
impl Default for LandCaravans {
    fn default() -> Self {
        Self {
            next: 1,
            tick: 0,
            active: Vec::new(),
            events: VecDeque::new(),
        }
    }
}

impl LandCaravans {
    pub fn active(&self) -> &[Caravan] {
        &self.active
    }
    pub fn events(&self) -> impl DoubleEndedIterator<Item = &CaravanEvent> {
        self.events.iter()
    }
    pub fn crew_is_away(&self, worker: u32) -> bool {
        self.active.iter().any(|c| c.crew == worker)
    }
    pub fn away_from(&self, origin: u32) -> Option<u32> {
        self.active
            .iter()
            .find(|c| c.origin == origin)
            .map(|c| c.crew)
    }
    pub fn pair_active(&self, a: u32, b: u32) -> bool {
        self.active
            .iter()
            .any(|v| (v.origin, v.destination) == (a, b) || (v.origin, v.destination) == (b, a))
    }
    pub fn has_history(&self) -> bool {
        self.next != 1
    }
    pub(super) fn hash_into(&self, mut mix: impl FnMut(u64)) {
        if !self.has_history() {
            return;
        }
        mix(0x4341_5256);
        mix(self.tick);
        mix(u64::from(self.next));
        for r in &self.active {
            for n in [
                r.id.into(),
                r.origin.into(),
                r.destination.into(),
                r.crew.into(),
                r.position.0.into(),
                r.position.1.into(),
                r.cargo as u64,
                u64::from(r.returning),
                r.cursor as u64,
                r.blocked.into(),
                u64::from(r.unavailable),
                r.route.len() as u64,
            ] {
                mix(n);
            }
            for &(x, y) in &r.route {
                mix(x.into());
                mix(y.into());
            }
        }
        for e in &self.events {
            for n in [
                e.id.into(),
                e.tick,
                e.origin.into(),
                e.destination.into(),
                e.crew.into(),
                e.position.0.into(),
                e.position.1.into(),
                e.kind as u64,
                e.cargo as u64,
                e.units.into(),
            ] {
                mix(n);
            }
        }
    }
    pub fn ports_busy(&self, a: u32, b: u32) -> bool {
        self.active.iter().any(|r| {
            [r.origin, r.destination].contains(&a) || [r.origin, r.destination].contains(&b)
        })
    }
    fn note(&mut self, tick: u64, c: &Caravan, kind: CaravanEventKind, units: u16) {
        if self.events.len() == MAX_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(CaravanEvent {
            id: c.id,
            tick,
            origin: c.origin,
            destination: c.destination,
            crew: c.crew,
            position: c.position,
            kind,
            cargo: c.cargo,
            units,
        });
    }

    /// Explicitly charge a single origin for travel provisions and timber only
    /// after eligibility, actual resident, route and storage checks succeed.
    pub fn launch(
        &mut self,
        civ: &mut Civilizations,
        origin: u32,
        destination: u32,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<u32, CaravanError> {
        self.launch_using(civ, origin, destination, |side, start, end, traits| {
            route(side, start, end, &terrain, traits)
        })
    }

    /// Use exactly one chosen wet midpoint. All other edges are ordinary
    /// routes and a failed path never spends provisions or reserves a worker.
    pub fn launch_bridged(
        &mut self,
        civ: &mut Civilizations,
        origin: u32,
        destination: u32,
        midpoint: Tile,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        crossing: impl Fn(Tile, Tile, &TerrainQuery<'_>, super::Traits) -> bool,
    ) -> Result<u32, CaravanError> {
        self.launch_using(civ, origin, destination, |side, start, end, traits| {
            bridge_route(side, start, end, midpoint, &terrain, traits, crossing)
        })
    }

    fn launch_using(
        &mut self,
        civ: &mut Civilizations,
        origin: u32,
        destination: u32,
        plan: impl FnOnce(u16, Tile, Tile, super::Traits) -> Option<Vec<Tile>>,
    ) -> Result<u32, CaravanError> {
        let a = civ.index(origin).ok_or(CaravanError::MissingTown)?;
        let b = civ.index(destination).ok_or(CaravanError::MissingTown)?;
        let [from, to] = [civ.towns[a], civ.towns[b]];
        if a == b || from.residents < 2 || to.residents == 0 {
            return Err(CaravanError::IncompatibleTowns);
        }
        if (!civ.is_frontier() && self.active.len() == MAX_ACTIVE)
            || self.next == u32::MAX
            || self.ports_busy(origin, destination)
            || civ.migration_port_busy(origin, destination)
            || civ.voyages.iter().any(
                |Voyage {
                     origin: o,
                     destination: d,
                     ..
                 }| {
                    [origin, destination].contains(o) || [origin, destination].contains(d)
                },
            )
        {
            return Err(CaravanError::Busy);
        }
        if !contract(civ, a, b) {
            return Err(CaravanError::NoContract);
        }
        if from.wood < PARCEL
            || civ.frontier.as_ref().is_some_and(|f|
                from.stone.saturating_add(f.incoming(origin,Job::Quarry))>MAX_STOCK-PARCEL ||
                to.wood.saturating_add(f.incoming(destination,Job::Fell))>MAX_STOCK-PARCEL)
            || from.food < u16::from(from.residents) * 2 + PROVISIONS
            || to.stone < PARCEL
            || to.wood > MAX_STOCK - PARCEL
        {
            return Err(CaravanError::NoSupplies);
        }
        let start = (from.x, from.y);
        let route = plan(civ.side, start, (to.x, to.y), from.culture.traits())
            .ok_or(CaravanError::NoRoute)?;
        let actor = civ
            .workers
            .iter()
            .enumerate()
            .filter(|(_, w)| {
                w.town == origin && (w.x, w.y) == start && w.hp >= 70
                    && (!civ.is_frontier() || !civ.leader(origin).is_some_and(|l|l.worker_id==w.id))
                    && !civ.worker_away(w.id) && !civ.is_hauling(w.id)
            })
            .min_by_key(|(_, w)| w.id)
            .map(|(index, _)| index)
            .ok_or(CaravanError::NoCrew)?;
        let actor = &mut civ.workers[actor];
        let crew = actor.id;
        actor.job = Job::Rest;
        civ.towns[a].wood -= PARCEL;
        civ.towns[a].food -= PROVISIONS;
        let id = self.next;
        self.next += 1;
        let caravan = Caravan {
            id,
            origin,
            destination,
            crew,
            position: start,
            cargo: Cargo::Timber,
            returning: false,
            route,
            cursor: 0,
            blocked: 0,
            unavailable: false,
        };
        self.note(civ.tick, &caravan, CaravanEventKind::Launched, PARCEL);
        self.active.push(caravan);
        Ok(id)
    }

    /// Return without unloading on the next authoritative tick. Already
    /// exchanged stone continues home; no retroactive second barter.
    pub fn cancel(&mut self, civ: &Civilizations, id: u32) -> bool {
        let Some(index) = self.active.iter().position(|r| r.id == id && !r.returning) else {
            return false;
        };
        self.active[index].returning = true;
        let c = self.active[index].clone();
        self.note(civ.tick, &c, CaravanEventKind::TurningBack, PARCEL);
        true
    }

    /// Step once after the application's native civic clock advances. Crew
    /// retains its native CORTEX handle and allegiance; only tile and Rest
    /// role change here. Current hazards can stop the route but not mint food.
    pub fn step(
        &mut self,
        civ: &mut Civilizations,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        crossed: impl FnMut(Tile, Tile),
    ) {
        self.step_with_crossings(civ, terrain, crossed, |_, _, _, _, _| false);
    }

    pub fn step_with_crossings(
        &mut self,
        civ: &mut Civilizations,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        mut crossed: impl FnMut(Tile, Tile),
        crossing: impl Fn(u32, Tile, Tile, &TerrainQuery<'_>, super::Traits) -> bool,
    ) {
        let tick = civ.tick;
        if tick <= self.tick {
            return;
        }
        self.tick = tick;
        let mut reserved: BTreeSet<_> = self.active.iter().map(|r| r.position).collect();
        // The ordinary reservation includes all starting tiles. Two carts
        // already returning home could otherwise wait forever, each blocking
        // the other's only legal next step. Reserve a reciprocal crossing as
        // one decision, with both actors and both directions preflighted.
        let mut passing = BTreeSet::new();
        if civ.is_frontier() && self.active.len() > 1 {
            let returning: BTreeMap<_, _> = self.active.iter()
                .filter(|c| c.returning && c.cursor > 0)
                .map(|c| (c.position, c))
                .collect();
            let ready = |cart: &Caravan, target: Tile| {
                let traits = civ.towns[cart.origin as usize - 1].culture.traits();
                super::distance(cart.position, target) == 1
                    && civ.workers.iter().any(|w| {
                        w.id == cart.crew && w.town == cart.origin && w.hp > 0
                            && (w.x, w.y) == cart.position
                    })
                    && (legal_edge(cart.position, target, &terrain, traits)
                        || crossing(cart.id, cart.position, target, &terrain, traits))
            };
            for &cart in returning.values() {
                let Some(&other) = returning.get(&cart.route[cart.cursor - 1]) else {
                    continue;
                };
                if cart.id < other.id && other.route[other.cursor - 1] == cart.position
                    && ready(cart, other.position) && ready(other, cart.position)
                {
                    passing.insert(cart.id);
                    passing.insert(other.id);
                }
            }
        }
        for mut c in std::mem::take(&mut self.active) {
            let Some(crew) = civ.workers.iter().position(|w| {
                w.id == c.crew && w.town == c.origin && w.hp > 0 && (w.x, w.y) == c.position
            }) else {
                if !c.unavailable {
                    self.note(tick, &c, CaravanEventKind::CrewUnavailable, PARCEL);
                }
                c.unavailable = true;
                self.active.push(c);
                continue;
            };
            c.unavailable = false;
            let a = c.origin as usize - 1;
            let b = c.destination as usize - 1;
            if !c.returning && (civ.towns[b].residents == 0 || !contract(civ, a, b)) {
                self.turn(tick, &mut c);
            }
            let traits = civ.towns[a].culture.traits();
            if c.returning && c.cursor == 0 {
                if ground(c.position, &terrain, traits).is_some() && self.credit_return(civ, a, &c)
                {
                    continue;
                }
                self.block(tick, &mut c);
                self.active.push(c);
                continue;
            }
            let next = if c.returning {
                c.cursor - 1
            } else {
                c.cursor + 1
            };
            let target = c.route[next];
            let last = c.route.len() - 1;
            let check_landing = next == last && !c.returning;
            let receiver = civ.towns[b];
            if (!passing.contains(&c.id)
                && (reserved.contains(&target)
                    || !(legal_edge(c.position, target, &terrain, traits)
                        || (super::distance(c.position, target) == 1
                            && crossing(c.id, c.position, target, &terrain, traits)))))
                || (check_landing
                    && (receiver.stone < PARCEL
                        || receiver.wood > MAX_STOCK - PARCEL
                        || ground(target, &terrain, receiver.culture.traits()).is_none()))
            {
                self.block(tick, &mut c);
                self.active.push(c);
                continue;
            }
            let origin = c.position;
            reserved.insert(target);
            c.cursor = next;
            c.position = target;
            c.blocked = 0;
            let w = &mut civ.workers[crew];
            (w.x, w.y) = target;
            w.job = Job::Rest;
            crossed(origin, target);
            if check_landing {
                civ.towns[b].stone -= PARCEL;
                civ.towns[b].wood += PARCEL;
                c.cargo = Cargo::Stone;
                c.returning = true;
                self.note(tick, &c, CaravanEventKind::Exchanged, PARCEL);
                if civ.is_frontier() {
                    civ.remember(c.origin, c.destination, super::EventKind::Trade, u32::from(PARCEL) * 2);
                }
            } else if next == 0 && self.credit_return(civ, a, &c) {
                continue;
            }
            self.active.push(c);
        }
    }

    fn credit_return(&mut self, civ: &mut Civilizations, origin: usize, c: &Caravan) -> bool {
        let town = &mut civ.towns[origin];
        let stock = match c.cargo {
            Cargo::Timber => &mut town.wood,
            Cargo::Stone => &mut town.stone,
        };
        if town.residents == 0 || *stock > MAX_STOCK - PARCEL {
            return false;
        }
        *stock += PARCEL;
        if c.cargo == Cargo::Timber {
            self.note(civ.tick, c, CaravanEventKind::Refunded, PARCEL);
        }
        self.note(civ.tick, c, CaravanEventKind::Returned, PARCEL);
        true
    }

    fn turn(&mut self, tick: u64, c: &mut Caravan) {
        c.returning = true;
        self.note(tick, c, CaravanEventKind::TurningBack, PARCEL);
    }
    fn block(&mut self, tick: u64, c: &mut Caravan) {
        if c.blocked == 0 {
            self.note(tick, c, CaravanEventKind::Blocked, 0);
        }
        c.blocked = c.blocked.saturating_add(1);
        if !c.returning && c.blocked >= BLOCK_BEFORE_RETURN {
            self.turn(tick, c);
        }
    }
}

fn contract(civ: &Civilizations, a: usize, b: usize) -> bool {
    let relation = civ.relations[a][b];
    relation != Relation::War
        && (relation == Relation::Trade || civ.accords[a][b] == Accord::Alliance)
}
fn ground(
    p: Tile,
    terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    traits: super::Traits,
) -> Option<EntropyCell> {
    terrain(p.0, p.1).filter(|cell| safe(cell, traits) && cell.ice_mu < 64 && !cell.is_pillar)
}
fn legal_edge(
    from: Tile,
    to: Tile,
    terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    traits: super::Traits,
) -> bool {
    ground(from, terrain, traits)
        .zip(ground(to, terrain, traits))
        .is_some_and(|(a, b)| a.elevation_cm.abs_diff(b.elevation_cm) <= MAX_SLOPE_CM)
}
fn route(
    side: u16,
    start: Tile,
    end: Tile,
    terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    traits: super::Traits,
) -> Option<Vec<Tile>> {
    route_avoiding(side, start, end, terrain, traits, |_| false)
}

fn route_avoiding(
    side: u16,
    start: Tile,
    end: Tile,
    terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    traits: super::Traits,
    avoid: impl Fn(Tile) -> bool,
) -> Option<Vec<Tile>> {
    if super::distance(start, end) > MAX_ROUTE as u32 || ground(start, terrain, traits).is_none() {
        return None;
    }
    let mut prev = BTreeMap::from([(start, start)]);
    let mut queue = VecDeque::from([(start, 0)]);
    while let Some((p, steps)) = queue.pop_front() {
        if p == end {
            let mut result = vec![p];
            let mut q = p;
            while q != start {
                q = *prev.get(&q)?;
                result.push(q);
            }
            result.reverse();
            return Some(result);
        }
        if steps == MAX_ROUTE {
            continue;
        }
        for (dx, dy) in [(0i16, -1i16), (-1, 0), (1, 0), (0, 1)] {
            let Some(x) = p.0.checked_add_signed(dx) else {
                continue;
            };
            let Some(y) = p.1.checked_add_signed(dy) else {
                continue;
            };
            let next = (x, y);
            if x >= side
                || y >= side
                || prev.contains_key(&next)
                || avoid(next)
                || !legal_edge(p, next, terrain, traits)
            {
                continue;
            }
            if prev.len() == MAX_VISITED {
                continue;
            }
            prev.insert(next, p);
            queue.push_back((next, steps + 1));
        }
    }
    None
}

fn bridge_route(
    side: u16,
    start: Tile,
    end: Tile,
    midpoint: Tile,
    terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    traits: super::Traits,
    crossing: impl Fn(Tile, Tile, &TerrainQuery<'_>, super::Traits) -> bool,
) -> Option<Vec<Tile>> {
    let (x, y) = midpoint;
    if x >= side
        || y >= side
        || midpoint == start
        || midpoint == end
        || !terrain(x, y).is_some_and(|c| c.water_mu > 32)
    {
        return None;
    }
    let mut best: Option<Vec<Tile>> = None;
    // One direction across each axis, then the reverse. The callback owns
    // actual bridge existence and terrain authorization, not this search.
    for (dx, dy) in [(0i16, -1i16), (-1, 0), (1, 0), (0, 1)] {
        let (Some(ax), Some(ay), Some(bx), Some(by)) = (
            x.checked_add_signed(dx),
            y.checked_add_signed(dy),
            x.checked_add_signed(-dx),
            y.checked_add_signed(-dy),
        ) else {
            continue;
        };
        let (a, b) = ((ax, ay), (bx, by));
        if ax >= side
            || ay >= side
            || bx >= side
            || by >= side
            || a == end
            || b == start
            || ground(a, terrain, traits).is_none()
            || ground(b, terrain, traits).is_none()
            || !crossing(a, midpoint, terrain, traits)
            || !crossing(midpoint, b, terrain, traits)
            || !crossing(b, midpoint, terrain, traits)
            || !crossing(midpoint, a, terrain, traits)
        {
            continue;
        }
        let Some(mut route) = route_avoiding(side, start, a, terrain, traits, |p| {
            p == midpoint || p == b || p == end
        }) else {
            continue;
        };
        let Some(tail) = route_avoiding(side, b, end, terrain, traits, |p| {
            p == midpoint || route.contains(&p)
        }) else {
            continue;
        };
        route.push(midpoint);
        route.extend(tail);
        if route.len() <= MAX_ROUTE + 1
            && best
                .as_ref()
                .map_or(true, |prev| (route.len(), &route) < (prev.len(), prev))
        {
            best = Some(route);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::civilizations::{CivicCheckpointError, Culture, Decree};
    use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyMaterial, EntropyWorld};
    use std::cell::RefCell;

    fn terrain() -> EntropyWorld {
        let mut world = EntropyWorld::new(
            32,
            32,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        let dry = EntropyCell {
            material: EntropyMaterial::Soil,
            ..Default::default()
        };
        for x in 7..=16 {
            world.set_cell(x, 12, dry).unwrap();
        }
        world
    }
    fn start(world: &EntropyWorld) -> Civilizations {
        let mut civ = Civilizations::new(7, 32);
        let tile = |x, y| world.get_cell(i32::from(x), i32::from(y));
        assert_eq!(civ.found(Culture::Verdant, 9, 12, tile), Some(1));
        assert_eq!(civ.found(Culture::Stonekin, 15, 12, tile), Some(2));
        civ
    }
    fn advance(civ: &mut Civilizations, terrain: &mut EntropyWorld, tick: u64) {
        let surface = RefCell::new(terrain);
        civ.step_measured(
            tick,
            |x, y| surface.borrow().get_cell(i32::from(x), i32::from(y)),
            |_| Default::default(),
            |x, y, j, wanted| crate::harvest_real(&mut surface.borrow_mut(), x, y, j, wanted),
        );
    }
    fn stores(c: &Civilizations) -> [(u16, u16); 2] {
        [
            (c.towns[0].wood, c.towns[0].stone),
            (c.towns[1].wood, c.towns[1].stone),
        ]
    }

    #[test]
    fn opposing_returns_require_both_live_crews_and_both_safe_directions() {
        let road = |x, y| (y == 12 && (4..=22).contains(&x)).then_some(EntropyCell {
            material: EntropyMaterial::Soil,
            ..Default::default()
        });
        for (frontier, reverse) in [(true, false), (true, true), (false, false)] {
            let mut civ = Civilizations::new_with_frontier(7, 32, crate::Ruleset::V020, frontier);
            for x in [4, 10, 16, 22] {
                civ.found(Culture::Verdant, x, 12, road).unwrap();
            }
            let mut carts = LandCaravans::default();
            for (origin, destination) in [(1, 3), (4, 2)] {
                civ.decree(origin, destination, Decree::Alliance).unwrap();
                carts.launch(&mut civ, origin, destination, road).unwrap();
            }
            // Reproduce the two returning stone carts observed in world 9181.
            for (c, cursor) in carts.active.iter_mut().zip([9, 10]) {
                c.returning = true;
                c.cursor = cursor;
                c.position = c.route[c.cursor];
                let actor = civ.workers.iter_mut().find(|w| w.id == c.crew).unwrap();
                (actor.x, actor.y) = c.position;
                let recipient = &mut civ.towns[c.destination as usize - 1];
                recipient.stone -= PARCEL;
                recipient.wood += PARCEL;
                c.cargo = Cargo::Stone;
            }
            if reverse { carts.active.reverse(); }
            let mut moves = Vec::new();
            let blocked = |x, y| road(x, y).map(|mut cell| {
                if x == 12 { cell.water_mu = 90; }
                cell
            });
            civ.tick = 1;
            let first = carts.active[0].id;
            carts.step_with_crossings(&mut civ, blocked, |a,b| moves.push((a,b)),
                |id, _, _, _, _| id == first);
            assert!(moves.is_empty(), "one-way permission cannot approve a pair");
            let missing = carts.active[0].crew;
            let actor = civ.workers.iter().position(|w| w.id == missing).unwrap();
            civ.workers[actor].hp = 0;
            civ.tick = 2;
            carts.step(&mut civ, road, |a,b| moves.push((a,b)));
            assert!(moves.is_empty());
            civ.workers[actor].hp = 100;
            civ.tick = 3;
            carts.step(&mut civ, road, |a,b| moves.push((a,b)));
            if !frontier {
                assert!(moves.is_empty());
                continue;
            }
            moves.sort_unstable();
            assert_eq!(moves, [((12,12),(13,12)), ((13,12),(12,12))]);
            for t in 4..=16 {
                civ.tick = t;
                carts.step(&mut civ, road, |a,b| moves.push((a,b)));
            }
            assert!(carts.active.is_empty());
            assert_eq!(moves.len(), 19);
            assert_eq!(carts.events().filter(|e| e.kind == CaravanEventKind::Returned).count(), 2);
            assert_eq!((civ.towns[0].stone, civ.towns[3].stone), (6,6));
            assert_eq!(civ.towns.iter().map(|t| t.stone).sum::<u16>(), 16);
        }
    }

    #[test]
    fn exact_bridge_crossing_reserves_live_crew_and_barters_only_once() {
        let mut surface = terrain();
        let mid = (12, 12);
        surface
            .set_cell(
                12,
                12,
                EntropyCell {
                    material: EntropyMaterial::Sand,
                    water_mu: 120,
                    ..Default::default()
                },
            )
            .unwrap();
        let tile = |x, y| surface.get_cell(i32::from(x), i32::from(y));
        let mut civ = start(&surface);
        civ.decree(1, 2, Decree::Alliance).unwrap();
        let mut caravans = LandCaravans::default();
        let before = stores(&civ);
        let funds = civ.towns[0].food;
        assert_eq!(
            caravans.launch(&mut civ, 1, 2, tile),
            Err(CaravanError::NoRoute)
        );
        assert_eq!(
            caravans.launch_bridged(&mut civ, 1, 2, mid, tile, |_, _, _, _| false),
            Err(CaravanError::NoRoute)
        );
        assert_eq!(stores(&civ), before);
        assert_eq!(civ.towns[0].food, funds);

        let allows = |a, b, t: &TerrainQuery<'_>, _: super::super::Traits| {
            ((a == mid && matches!(b, (11, 12) | (13, 12)))
                || (b == mid && matches!(a, (11, 12) | (13, 12))))
                && t(mid.0, mid.1).is_some_and(|c| c.water_mu == 120)
        };
        let id = caravans
            .launch_bridged(&mut civ, 1, 2, mid, tile, allows)
            .unwrap();
        assert_eq!(
            caravans.active()[0].route(),
            &[
                (9, 12),
                (10, 12),
                (11, 12),
                mid,
                (13, 12),
                (14, 12),
                (15, 12)
            ]
        );
        let crew = caravans.active()[0].crew;
        let mut crossed = Vec::new();
        for tick in 1..=13 {
            civ.tick = tick;
            caravans.step_with_crossings(
                &mut civ,
                tile,
                |a, b| crossed.push((a, b)),
                |i, a, b, t, traits| i == id && tick != 3 && allows(a, b, t, traits),
            );
            if tick == 3 {
                assert_eq!(caravans.active()[0].position, (11, 12));
                assert_eq!(stores(&civ), [(2, 4), (4, 4)]);
            }
        }
        assert!(caravans.active().is_empty());
        assert_eq!(stores(&civ), [(2, 6), (6, 2)]);
        assert_eq!(civ.towns[0].food, funds - PROVISIONS);
        assert_eq!(
            caravans
                .events()
                .filter(|e| e.kind == CaravanEventKind::Exchanged)
                .count(),
            1
        );
        assert_eq!(
            crossed
                .iter()
                .filter(|(a, b)| *a == mid || *b == mid)
                .count(),
            4
        );
        let worker = civ
            .workers()
            .iter()
            .find(|worker| worker.id == crew)
            .unwrap();
        assert_eq!((worker.x, worker.y), (9, 12));
        assert_eq!(tile(mid.0, mid.1).unwrap().water_mu, 120);
    }

    #[test]
    fn physical_barter_debits_real_opening_stock_and_returns_native_crew_once() {
        let mut world = terrain();
        let mut civ = start(&world);
        let plain = civ.state_hash();
        assert!(civ.encode_civic_checkpoint().is_ok());
        assert_eq!(
            civ.launch_caravan(1, 2, |x, y| world.get_cell(x.into(), y.into())),
            Err(CaravanError::NoContract)
        );
        assert_eq!(civ.state_hash(), plain);
        civ.decree(1, 2, Decree::Alliance).unwrap();
        assert_eq!(stores(&civ), [(4, 4), (4, 4)]);
        let start_food = civ.towns[0].food;
        let id = civ
            .launch_caravan(1, 2, |x, y| world.get_cell(x.into(), y.into()))
            .unwrap();
        assert_eq!(civ.towns[0].food, start_food - PROVISIONS);
        assert_eq!(stores(&civ), [(2, 4), (4, 4)]);
        assert_eq!(
            civ.encode_civic_checkpoint(),
            Err(CivicCheckpointError::UnsupportedHistory)
        );
        let crew = civ.caravans()[0].crew;
        let original = *civ.workers().iter().find(|w| w.id == crew).unwrap();
        let brain = civ.cortex.snapshot_agent(original.brain).unwrap();
        assert!(civ.worker_away(crew));
        assert_eq!(
            civ.launch_caravan(2, 1, |x, y| world.get_cell(x.into(), y.into())),
            Err(CaravanError::Busy)
        );
        for tick in 1..=5 {
            advance(&mut civ, &mut world, tick);
            assert_eq!(civ.caravans()[0].position, (9 + tick as u16, 12));
            assert_eq!(stores(&civ), [(2, 4), (4, 4)]);
            let current = civ.workers().iter().find(|w| w.id == crew).unwrap();
            assert_eq!(
                (current.brain, current.town, current.job),
                (original.brain, 1, Job::Rest)
            );
            assert_eq!(
                civ.cortex
                    .snapshot_agent(current.brain)
                    .unwrap()
                    .completed_steps,
                brain.completed_steps
            );
        }
        advance(&mut civ, &mut world, 6);
        assert!(civ.caravans()[0].returning);
        assert_eq!(civ.caravans()[0].cargo, Cargo::Stone);
        assert_eq!(stores(&civ), [(2, 4), (6, 2)]);
        assert!(!civ.cancel_caravan(id));
        for tick in 7..=12 {
            advance(&mut civ, &mut world, tick);
        }
        assert!(civ.caravans().is_empty());
        assert_eq!(
            civ.encode_civic_checkpoint(),
            Err(CivicCheckpointError::UnsupportedHistory)
        );
        assert_eq!(stores(&civ), [(2, 6), (6, 2)]);
        let actor = civ.workers().iter().find(|w| w.id == crew).unwrap();
        assert_eq!(
            (actor.brain, actor.town, actor.x, actor.y),
            (original.brain, 1, 9, 12)
        );
        assert!(!civ.worker_away(crew));
        assert_eq!(
            civ.caravan_events()
                .map(|e| (e.kind, e.position))
                .collect::<Vec<_>>(),
            [
                (CaravanEventKind::Launched, (9, 12)),
                (CaravanEventKind::Exchanged, (15, 12)),
                (CaravanEventKind::Returned, (9, 12))
            ]
        );
    }

    #[test]
    fn denied_flooded_path_and_mid_route_flood_or_cancel_refund_only_real_parcel() {
        for cancel in [false, true] {
            let mut world = terrain();
            let mut civ = start(&world);
            civ.decree(1, 2, Decree::Alliance).unwrap();
            let cell = world.get_cell(12, 12).unwrap();
            world
                .set_cell(
                    12,
                    12,
                    EntropyCell {
                        water_mu: 64,
                        ..cell
                    },
                )
                .unwrap();
            let baseline = civ.state_hash();
            assert_eq!(
                civ.launch_caravan(1, 2, |x, y| world.get_cell(x.into(), y.into())),
                Err(CaravanError::NoRoute)
            );
            assert_eq!(civ.state_hash(), baseline);
            world.set_cell(12, 12, cell).unwrap();
            let id = civ
                .launch_caravan(1, 2, |x, y| world.get_cell(x.into(), y.into()))
                .unwrap();
            for tick in 1..=2 {
                advance(&mut civ, &mut world, tick);
            }
            assert_eq!(civ.caravans()[0].position, (11, 12));
            if cancel {
                assert!(civ.cancel_caravan(id));
                assert!(!civ.cancel_caravan(id));
            } else {
                world
                    .set_cell(
                        12,
                        12,
                        EntropyCell {
                            water_mu: 64,
                            ..cell
                        },
                    )
                    .unwrap();
            }
            for tick in 3..=7 {
                advance(&mut civ, &mut world, tick);
            }
            assert!(civ.caravans().is_empty());
            assert_eq!(stores(&civ), [(4, 4), (4, 4)]);
            assert_eq!(civ.towns[0].food, 16);
            assert!(!civ
                .caravan_events()
                .any(|e| e.kind == CaravanEventKind::Exchanged));
            assert_eq!(
                civ.caravan_events()
                    .filter(|e| e.kind == CaravanEventKind::Refunded)
                    .count(),
                1
            );
            assert_eq!(
                civ.caravan_events()
                    .any(|e| e.kind == CaravanEventKind::Blocked),
                !cancel
            );
        }
    }
}

#[cfg(test)]
#[path = "land_caravan_checkpoint.rs"]
mod checkpoint;
