// SPDX-License-Identifier: Apache-2.0
//! Placed settlements for opt-in frontier histories. One site per tile.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

#[path = "civilizations/frozen_districts.rs"]
mod frozen_districts;
#[path = "civilizations/district_plan.rs"]
mod district_plan;

#[cfg(test)]
#[path = "civilizations_frontier_tests.rs"]
mod tests;

pub(super) const PANTRY: u16 = 60_000;

/// A real worker's current district assignment. During a delivery, job
/// identifies the carried goods (Forage, Fell, Quarry) and units is the
/// outstanding load. No goods enter the town's stock before arrival.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CivicTask {
    pub role: CivicRole,
    pub job: Job,
    pub target: Tile,
    pub units: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CivicRole {
    Gather,
    Build,
    Tend,
    Deliver,
    Rest,
}

/// Ownership of a construction site's paid timber and stone.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CivicSupply {
    Reserved { store: Tile },
    Carried { worker: u32 },
    OnSite,
    Lost,
}

/// Material balance across all district workers for one resource.
/// The difference between collected and delivered + lost is still in transit.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CivicFreight {
    pub collected: u64,
    pub delivered: u64,
    pub lost: u64,
}

#[derive(Clone, Copy)]
pub(super) struct Duty {
    pub(super) job: Job,
    pub(super) target: Tile,
    pub(super) field: Option<usize>,
    role: CivicRole,
}

impl Duty {
    fn at(job: Job, target: Tile) -> Self {
        Self {
            job,
            target,
            field: None,
            role: if job == Job::Rest {
                CivicRole::Rest
            } else {
                CivicRole::Gather
            },
        }
    }

    fn delivery(task: CivicTask) -> Self {
        Self {
            job: task.job,
            target: task.target,
            field: None,
            role: CivicRole::Deliver,
        }
    }

    fn build(target: Tile) -> Self {
        Self {
            role: CivicRole::Build,
            ..Duty::at(Job::Rest, target)
        }
    }

    pub(super) fn connects_sites(self) -> bool {
        matches!(self.role, CivicRole::Build | CivicRole::Deliver | CivicRole::Tend)
    }

    pub(super) fn returning(self) -> bool {
        self.role == CivicRole::Deliver
    }

    pub(super) fn work(self, here: Tile) -> Job {
        if self.target == here && !self.returning() {
            self.job
        } else {
            Job::Rest
        }
    }
}

/// Reuse only storage, never routes. A harvest or new danger can change
/// permissions even between two adjacent workers on the same tick.
#[derive(Default)]
pub(super) struct Walking {
    pub(super) contours: bool,
    distance: Vec<u16>,
    seen: Vec<usize>,
    queue: std::collections::BinaryHeap<std::cmp::Reverse<(u32, u32, Tile, Tile)>>,
}

impl Walking {
    /// Prefer a legal step directly towards the work, then a local detour.
    /// Revalidate on each move because an edited tile can cut the route.
    pub(super) fn move_to(
        &mut self,
        side: u16,
        t: Town,
        here: Tile,
        goal: Tile,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Option<Tile> {
        if here == goal || here.0 >= side || here.1 >= side || goal.0 >= side || goal.1 >= side {
            return None;
        }
        let pass = |q: Tile| terrain(q.0, q.1).is_some_and(|c| ground(&c, t.culture.traits()));
        if !pass(goal) {
            return None;
        }
        // A step that merely decreases the distance can bounce indefinitely
        // against a wall. Verify a complete Manhattan path or find a detour.
        let straight = |mut p: Tile, horizontal: bool| {
            while p != goal {
                if p.0 != goal.0 && (p.1 == goal.1 || horizontal) {
                    if p.0 < goal.0 {
                        p.0 += 1;
                    } else {
                        p.0 -= 1;
                    }
                } else if p.1 < goal.1 {
                    p.1 += 1;
                } else {
                    p.1 -= 1;
                }
                if !pass(p) {
                    return false;
                }
            }
            true
        };
        if let Some(q) = neighbors(here, side)
            .filter(|&q| distance(q, goal) < distance(here, goal) && pass(q))
            .filter(|&q| straight(q, true) || straight(q, false))
            .min_by_key(|&(x, y)| {
                let penalty = if self.contours {
                    let at = terrain(here.0, here.1).unwrap_or_default();
                    let next = terrain(x, y).unwrap_or_default();
                    at.elevation_cm.abs_diff(next.elevation_cm)
                        .saturating_add(u32::from(next.vegetation_mu) / 20)
                        .saturating_add(u32::from(next.water_mu))
                } else {
                    u32::from(x.abs_diff(t.x) % 4 != 0 && y.abs_diff(t.y) % 4 != 0)
                };
                (penalty, x, y)
            })
        {
            return Some(q);
        }
        // Prefer cells pointing back towards the destination. A wide riverbend
        // can exhaust an unweighted search even in a small district.
        use std::cmp::Reverse;
        // A search stops after discovering 192 tiles, so every legal cost
        // fits in a u16. Leave unvisited cells at the sentinel.
        let index = |(x, y): Tile| usize::from(y) * usize::from(side) + usize::from(x);
        let Self {
            contours: _,
            distance: cost,
            seen,
            queue,
        } = self;
        for i in seen.drain(..) {
            cost[i] = u16::MAX;
        }
        let area = usize::from(side) * usize::from(side);
        if area > cost.len() {
            cost.resize(area, u16::MAX);
        }
        queue.clear();
        seen.push(index(here));
        cost[index(here)] = 0;
        queue.push(Reverse((
            distance(here, goal),
            distance(here, goal),
            here,
            here,
        )));
        while let Some(Reverse((total, left, point, first))) = queue.pop() {
            let steps = total - left;
            if u32::from(cost[index(point)]) != steps {
                continue;
            }
            if point == goal {
                return Some(first);
            }
            if seen.len() >= 192 {
                break;
            }
            for q in neighbors(point, side) {
                if u32::from(cost[index(q)]) <= steps + 1 || !pass(q) {
                    continue;
                }
                let step = if point == here { q } else { first };
                let remaining = distance(q, goal);
                if cost[index(q)] == u16::MAX {
                    seen.push(index(q));
                }
                cost[index(q)] = (steps + 1) as u16;
                queue.push(Reverse((steps + 1 + remaining, remaining, q, step)));
            }
        }
        None
    }
}
#[cfg(test)]
#[path = "walking_tests.rs"]
mod walking_tests;

impl Civilizations {
    pub(super) fn plan_labor(
        &self,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Vec<Option<Duty>> {
        let Some(f) = self.frontier.as_ref() else {
            return Vec::new();
        };
        let mut available = vec![Vec::new(); self.towns.len()];
        let mut jobs = vec![None; self.workers.len()];
        for (i, w) in self.workers.iter().enumerate() {
            if w.hp > 0 && !self.worker_away(w.id) {
                let d = &f.districts[w.town as usize - 1];
                if d.supply == Some(CivicSupply::Carried { worker: w.id }) {
                    let b = f.buildings[d.project.expect("carrier requires an active site")];
                    jobs[i] = Some(Duty::build((b.x, b.y)));
                    continue;
                }
                if let Some(mut task) = f.tasks.get(&w.id).copied().filter(|task| task.units > 0) {
                    let t = self.towns[w.town as usize - 1];
                    if !terrain(task.target.0, task.target.1)
                        .is_some_and(|c| ground(&c, t.culture.traits()))
                    {
                        task.target = f.drop_site(t, (w.x, w.y), terrain);
                    }
                    jobs[i] = Some(Duty::delivery(task));
                } else {
                    available[w.town as usize - 1].push(i);
                }
            }
        }
        // A single set of local survey buffers serves all districts on this
        // tick. Keep the original scan order and tie breaking exactly.
        let mut crops = Vec::new();
        let mut logs = Vec::new();
        let mut rock = Vec::new();
        for (tidx, crews) in available.iter_mut().enumerate() {
            if crews.is_empty() {
                continue;
            }
            let t = self.towns[tidx];
            let d = &f.districts[tidx];
            let mut assign = |job: Duty| {
                if let Some((at, _)) = crews.iter().enumerate().min_by_key(|(_, idx)| {
                    let w = self.workers[**idx];
                    (distance((w.x, w.y), job.target), w.id)
                }) {
                    jobs[crews.swap_remove(at)] = Some(job);
                }
            };
            let famine = (t.food as usize) < 2 * d.population;
            if !famine || d.population >= 3 {
                if let Some(p) = d.project {
                    let b = f.buildings[p];
                    match d.supply {
                        Some(CivicSupply::Reserved { store }) => assign(Duty::build(store)),
                        Some(CivicSupply::OnSite) => assign(Duty::build((b.x, b.y))),
                        _ => {}
                    }
                }
            }
            for &field in &d.farms {
                let b = f.fields[field];
                if terrain(b.x, b.y)
                    .is_some_and(|cell| ground(&cell, t.culture.traits()) && arable(&cell))
                {
                    assign(Duty {
                        role: CivicRole::Tend,
                        job: Job::Forage,
                        target: (b.x, b.y),
                        field: Some(field),
                    });
                }
            }
            if crews.is_empty() {
                continue;
            }
            // Survey each district once. Every resource choice comes from
            // an actual local tile and is paid through the world's harvest.
            crops.clear();
            logs.clear();
            rock.clear();
            let reach = 6u16.max(u16::from(t.radius) + 3);
            let food_low = (t.food as usize) < d.population * 4 + 16;
            let wood_low = t.wood < 64;
            let stone_low = t.stone < 48;
            if food_low || wood_low || stone_low {
                for y in t.y.saturating_sub(reach)..=t.y.saturating_add(reach).min(self.side - 1) {
                    for x in
                        t.x.saturating_sub(reach)..=t.x.saturating_add(reach).min(self.side - 1)
                    {
                        let p = (x, y);
                        if distance((t.x, t.y), p) > u32::from(reach) || f.claimed.contains(&p) {
                            continue;
                        }
                        let Some(c) = terrain(x, y).filter(|c| ground(c, t.culture.traits()))
                        else {
                            continue;
                        };
                        // Spare mature groves except during a food crisis.
                        if self.heritage.is_some() && c.vegetation_mu >= 720 && !famine {
                            continue;
                        }
                        if food_low && c.material.is_flammable() && c.vegetation_mu >= 5 {
                            crops.push(p);
                        }
                        if wood_low
                            && ((c.material == EntropyMaterial::Timber && c.fuel_mu >= 12)
                                || (c.material == EntropyMaterial::Soil && c.vegetation_mu >= 18))
                        {
                            logs.push(p);
                        }
                        if stone_low
                            && matches!(
                                c.material,
                                EntropyMaterial::Stone | EntropyMaterial::Rubble
                            )
                            && c.durability >= 20
                        {
                            rock.push(p);
                        }
                    }
                }
            }
            let at_war = self.relations[tidx].contains(&Relation::War);
            for (k, &idx) in crews.iter().enumerate() {
                let w = self.workers[idx];
                // Keep available defenders on the ordinary CORTEX patrol path.
                if at_war && k % 4 == 0 {
                    continue;
                }
                let material = if !crops.is_empty() && (famine || k % 4 == 0) {
                    Some((Job::Forage, &crops))
                } else if !logs.is_empty() && (rock.is_empty() || k % 2 == 1) {
                    Some((Job::Fell, &logs))
                } else if !rock.is_empty() {
                    Some((Job::Quarry, &rock))
                } else if !crops.is_empty() {
                    Some((Job::Forage, &crops))
                } else {
                    None
                };
                if let Some((job, sites)) = material {
                    // Partition work across a dozen local patches per worker.
                    let offset = (w.id as usize * 17) % sites.len();
                    let goal = (0..sites.len().min(12))
                        .map(|n| sites[(offset + n) % sites.len()])
                        .min_by_key(|&p| distance((w.x, w.y), p))
                        .unwrap();
                    jobs[idx] = Some(Duty::at(job, goal));
                } else {
                    let b = f.buildings[f.beds.get(&w.id).map_or(d.homes[0], |bed| bed.building)];
                    jobs[idx] = Some(Duty::at(Job::Rest, (b.x, b.y)));
                }
            }
        }
        jobs
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CivicBuildingKind {
    Hall,
    House,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CivicBuilding {
    pub town: u32,
    pub x: u16,
    pub y: u16,
    pub kind: CivicBuildingKind,
    pub stage: Option<BuildStage>,
    pub ordinal: u32,
}

/// The home still belongs to a traveller while they are away on duty.
/// Only residents born here have a known birth date. For a founder,
/// entered is the first tick they appear in this world's population.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CivicAddress {
    pub town: u32,
    pub ordinal: u32,
    pub tile: Tile,
    pub entered: u64,
    pub born: bool,
    pub moved_in: u64,
}

#[derive(Clone, Copy)]
struct HouseholdBed {
    building: usize,
    entered: u64,
    born: bool,
    moved_in: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CivicField {
    pub town: u32,
    pub x: u16,
    pub y: u16,
    pub growth: u8,
    pub last_harvest: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CivicLane {
    pub town: u32,
    pub from: Tile,
    pub to: Tile,
    pub passes: u16,
}

#[derive(Default)]
pub(super) struct Frontier {
    beds: BTreeMap<u32, HouseholdBed>,
    occupancy: Vec<u8>,
    tasks: BTreeMap<u32, CivicTask>,
    freight: [CivicFreight; 3],
    buildings: Vec<CivicBuilding>,
    fields: Vec<CivicField>,
    lanes: Vec<CivicLane>,
    claimed: BTreeSet<Tile>,
    districts: Vec<District>,
    edges: BTreeMap<(Tile, Tile), usize>,
}

#[derive(Default)]
struct District {
    population: usize,
    hall_beds: usize,
    incoming: [u16; 3],
    homes: Vec<usize>,
    farms: Vec<usize>,
    project: Option<usize>,
    supply: Option<CivicSupply>,
}

fn extend<T: Copy>(rows: &mut Vec<Vec<T>>, initial: T) {
    let size = rows.len() + 1;
    for row in &mut *rows {
        row.push(initial);
    }
    rows.push(vec![initial; size]);
}

impl Civilizations {
    pub fn is_frontier(&self) -> bool {
        self.frontier.is_some()
    }

    pub fn buildings(&self) -> &[CivicBuilding] {
        self.frontier.as_ref().map_or(&[], |f| &f.buildings)
    }

    pub fn fields(&self) -> &[CivicField] {
        self.frontier.as_ref().map_or(&[], |f| &f.fields)
    }

    pub fn lanes(&self) -> &[CivicLane] {
        self.frontier.as_ref().map_or(&[], |f| &f.lanes)
    }

    pub fn task(&self, worker: u32) -> Option<CivicTask> {
        self.frontier.as_ref()?.tasks.get(&worker).copied()
    }

    pub fn address(&self, worker: u32) -> Option<CivicAddress> {
        let f = self.frontier.as_ref()?;
        let bed = f.beds.get(&worker)?;
        let home = f.buildings[bed.building];
        Some(CivicAddress {
            town: home.town,
            ordinal: home.ordinal,
            tile: (home.x, home.y),
            entered: bed.entered,
            born: bed.born,
            moved_in: bed.moved_in,
        })
    }

    /// Residents and capacity of the completed building at this town ordinal.
    pub fn occupancy(&self, town: u32, ordinal: u32) -> Option<(u8, u8)> {
        let f = self.frontier.as_ref()?;
        let d = f.districts.get(town.checked_sub(1)? as usize)?;
        let &idx = d.homes.get(ordinal as usize)?;
        Some((
            f.occupancy[idx],
            if ordinal == 0 { d.hall_beds as u8 } else { 4 },
        ))
    }

    pub fn is_hauling(&self, worker: u32) -> bool {
        self.task(worker).is_some_and(|task| task.units > 0) || self.build_load(worker).is_some()
    }

    pub fn build_supply(&self, town: u32) -> Option<CivicSupply> {
        self.frontier
            .as_ref()?
            .districts
            .get(town.checked_sub(1)? as usize)?
            .supply
    }

    /// A mixed construction load is kept separate from fresh harvests.
    /// Returns (wood, stone) only while the worker holds the parcel.
    pub fn build_load(&self, worker: u32) -> Option<(u16, u16)> {
        let f = self.frontier.as_ref()?;
        let idx = self.workers.binary_search_by_key(&worker, |w| w.id).ok()?;
        let town = self.workers[idx].town as usize - 1;
        if f.districts[town].supply != Some(CivicSupply::Carried { worker }) {
            return None;
        }
        let site = self.construction[town]?;
        Some((site.wood_paid, site.stone_paid))
    }

    pub fn freight(&self, job: Job) -> Option<CivicFreight> {
        self.frontier.as_ref()?.freight.get(job as usize).copied()
    }

    pub fn population(&self, town: u32) -> usize {
        let Some(i) = self.index(town) else { return 0 };
        self.frontier
            .as_ref()
            .map_or(self.towns[i].residents as usize, |f| {
                f.districts[i].population
            })
    }

    pub fn house_count(&self, town: u32) -> usize {
        let Some(i) = self.index(town) else { return 0 };
        self.frontier
            .as_ref()
            .map_or(self.towns[i].houses as usize, |f| {
                f.districts[i].homes.len()
            })
    }

    /// Each manual Frontier settlement starts in a five-bed founding hall.
    /// A migrant hall and every later residence each offer four beds.
    pub fn housing_capacity(&self, town: u32) -> usize {
        let Some(i) = self.index(town) else { return 0 };
        self.frontier
            .as_ref()
            .map_or(usize::from(self.towns[i].houses) * 4, |f| {
                let d = &f.districts[i];
                d.hall_beds + (d.homes.len() - 1) * 4
            })
    }

    pub(super) fn change_population(&mut self, i: usize, add: bool) {
        let old = self.population(self.towns[i].id);
        let total = if add { old + 1 } else { old.saturating_sub(1) };
        if let Some(f) = &mut self.frontier {
            f.districts[i].population = total;
        }
        // The byte fields remain a compatibility summary for old readers.
        self.towns[i].residents = total.min(255) as u8;
    }

    pub(super) fn can_found_at(&self, tile: Tile) -> bool {
        self.frontier
            .as_ref()
            .map_or(self.towns.len() < MAX_TOWNS, |f| !f.claimed.contains(&tile))
    }

    pub(super) fn register_hall(&mut self, migrant: Option<u32>) {
        let Some(f) = self.frontier.as_mut() else {
            return;
        };
        let t = *self.towns.last().expect("new town");
        self.fortified.push(false);
        self.fort_hp.push(0);
        self.construction.push(None);
        self.leaders.push(None);
        extend(&mut self.relations, Relation::Neutral);
        extend(&mut self.accords, Accord::None);
        extend(&mut self.last_decrees, None);
        extend(&mut self.grievances, 0);
        extend(&mut self.dispute_causes, None);
        f.claimed.insert((t.x, t.y));
        f.districts.push(District {
            population: t.residents as usize,
            hall_beds: 4.max(t.residents as usize),
            homes: vec![f.buildings.len()],
            ..District::default()
        });
        f.buildings.push(CivicBuilding {
            town: t.id,
            x: t.x,
            y: t.y,
            kind: CivicBuildingKind::Hall,
            stage: None,
            ordinal: 0,
        });
        let hall = f.buildings.len() - 1;
        f.occupancy.push(0);
        if let Some(resident) = migrant {
            f.move_in(resident, hall, self.tick, false);
        } else {
            let first = self.workers.len() - t.residents as usize;
            for w in &self.workers[first..] {
                f.move_in(w.id, hall, self.tick, false);
            }
        }
    }
}

fn ground(c: &EntropyCell, traits: Traits) -> bool {
    safe(c, traits) && !c.is_pillar && c.ice_mu == 0
}

fn arable(c: &EntropyCell) -> bool {
    c.material == EntropyMaterial::Soil && (c.soil_moisture_mu >= 12 || c.vegetation_mu >= 5)
}

fn neighbors((x, y): Tile, side: u16) -> impl Iterator<Item = Tile> {
    [(1, 0), (0, 1), (-1, 0), (0, -1)]
        .into_iter()
        .filter_map(move |(dx, dy)| {
            let p = (x.checked_add_signed(dx)?, y.checked_add_signed(dy)?);
            (p.0 < side && p.1 < side).then_some(p)
        })
}

impl Frontier {
    /// Count outstanding loads before authorizing another landscape debit.
    pub(super) fn incoming(&self, town: u32, job: Job) -> u16 {
        self.districts[town as usize - 1]
            .incoming
            .get(job as usize)
            .copied()
            .unwrap_or(0)
    }
    pub(super) fn open_home(&self, district: usize) -> Option<usize> {
        let d = &self.districts[district];
        d.homes.iter().copied().find(|&idx| {
            let cap = if self.buildings[idx].ordinal == 0 {
                d.hall_beds as u8
            } else {
                4
            };
            self.occupancy[idx] < cap
        })
    }

    pub(super) fn move_in(&mut self, id: u32, building: usize, tick: u64, born: bool) {
        let mut bed = self.beds.remove(&id).map_or(
            HouseholdBed {
                building,
                entered: tick,
                born,
                moved_in: tick,
            },
            |prior| {
                self.occupancy[prior.building] -= 1;
                prior
            },
        );
        bed.building = building;
        bed.moved_in = tick;
        self.occupancy[building] += 1;
        self.beds.insert(id, bed);
    }
    fn drop_site(
        &self,
        t: Town,
        from: Tile,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Tile {
        // Completed homes share storage. Prefer the closest safe doorstep,
        // with the hall as the fallback if every entrance is under threat.
        let mut best = (u32::MAX, (t.x, t.y));
        for &idx in &self.districts[t.id as usize - 1].homes {
            let b = self.buildings[idx];
            let tile = (b.x, b.y);
            let d = distance(from, tile);
            if d < best.0 && terrain(b.x, b.y).is_some_and(|c| ground(&c, t.culture.traits())) {
                best = (d, tile);
            }
        }
        best.1
    }

    pub(super) fn collect(
        &mut self,
        worker: Worker,
        town: Town,
        job: Job,
        units: u16,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) {
        debug_assert!(units > 0 && !self.tasks.get(&worker.id).is_some_and(|t| t.units != 0));
        let target = self.drop_site(town, (worker.x, worker.y), terrain);
        self.freight[job as usize].collected += u64::from(units);
        self.districts[town.id as usize - 1].incoming[job as usize] += units;
        self.tasks.insert(
            worker.id,
            CivicTask {
                role: CivicRole::Deliver,
                job,
                target,
                units,
            },
        );
    }

    pub(super) fn assign(&mut self, id: u32, duty: Option<Duty>) {
        if let Some(task) = self.tasks.get_mut(&id).filter(|t| t.units > 0) {
            // Shelter or an interrupted route never turns cargo into stock.
            if let Some(order) = duty.filter(|d| d.returning()) {
                task.target = order.target;
            }
            return;
        }
        if let Some(order) = duty {
            self.tasks.insert(
                id,
                CivicTask {
                    role: order.role,
                    job: order.job,
                    target: order.target,
                    units: 0,
                },
            );
        } else {
            self.tasks.remove(&id);
        }
    }

    pub(super) fn unload(
        &mut self,
        w: Worker,
        t: &mut Town,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) {
        let Some(task) = self.tasks.get_mut(&w.id) else {
            return;
        };
        if task.units == 0 || w.hp == 0 {
            return;
        }
        // A worker may reach another completed store first while seeking
        // shelter or detouring around a flooded street.
        if task.target != (w.x, w.y)
            && !self.districts[t.id as usize - 1].homes.iter().any(|&idx| {
                let b = self.buildings[idx];
                (w.x, w.y) == (b.x, b.y)
            })
        {
            return;
        }
        if !terrain(w.x, w.y).is_some_and(|c| ground(&c, t.culture.traits())) {
            return;
        }
        let (stock, limit) = match task.job {
            Job::Forage => (&mut t.food, PANTRY),
            Job::Fell => (&mut t.wood, MAX_STOCK),
            Job::Quarry => (&mut t.stone, MAX_STOCK),
            _ => unreachable!("only material jobs have loads"),
        };
        let accepted = task.units.min(limit.saturating_sub(*stock));
        *stock += accepted;
        task.units -= accepted;
        self.districts[t.id as usize - 1].incoming[task.job as usize] -= accepted;
        self.freight[task.job as usize].delivered += u64::from(accepted);
        if task.units == 0 {
            task.role = CivicRole::Rest;
            task.job = Job::Rest;
            task.target = (w.x, w.y);
        }
    }

    pub(super) fn lost(&mut self, w: Worker) {
        let id = w.id;
        if let Some(bed) = self.beds.remove(&id) {
            self.occupancy[bed.building] -= 1;
        }
        let d = &mut self.districts[w.town as usize - 1];
        if d.supply == Some(CivicSupply::Carried { worker: id }) {
            d.supply = Some(CivicSupply::Lost);
        }
        if let Some(task) = self.tasks.remove(&id).filter(|task| task.units > 0) {
            d.incoming[task.job as usize] -= task.units;
            self.freight[task.job as usize].lost += u64::from(task.units);
        }
    }

    /// Search only sites reachable on today's terrain. The town's two main
    /// axes and every fourth row and column are reserved as access lanes.
    fn lot(
        &self,
        t: Town,
        side: u16,
        field: bool,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Option<Tile> {
        let home = (t.x, t.y);
        let mut seen = BTreeSet::from([home]);
        let mut pending = VecDeque::from([home]);
        while let Some(p) = pending.pop_front() {
            for q in neighbors(p, side) {
                if !seen.insert(q) {
                    continue;
                }
                if distance(q, home) > u32::from(t.radius) + 3 {
                    continue;
                }
                let Some(cell) = terrain(q.0, q.1).filter(|c| ground(c, t.culture.traits())) else {
                    continue;
                };
                pending.push_back(q);
                if self.claimed.contains(&q)
                    || q.0.abs_diff(t.x) % 4 == 0
                    || q.1.abs_diff(t.y) % 4 == 0
                {
                    continue;
                }
                if !field || arable(&cell) {
                    return Some(q);
                }
            }
        }
        None
    }

    pub(super) fn walk(&mut self, town: u32, from: Tile, to: Tile) {
        if distance(from, to) != 1 {
            return;
        }
        let edge = (from.min(to), from.max(to));
        let index = self.edges.entry(edge).or_insert_with(|| {
            self.lanes.push(CivicLane {
                town,
                from: edge.0,
                to: edge.1,
                passes: 0,
            });
            self.lanes.len() - 1
        });
        let lane = &mut self.lanes[*index];
        lane.passes = lane.passes.saturating_add(1);
    }

    pub(super) fn harvest_field(&mut self, i: usize, tick: u64, room: u16, units: u16) -> u16 {
        let field = &mut self.fields[i];
        if field.growth < 100 {
            field.growth += 20;
            return 0;
        }
        if room < units {
            return 0;
        }
        field.growth = 0;
        field.last_harvest = tick;
        units
    }

    pub(super) fn hash(&self, mut mix: impl FnMut(u64)) {
        mix(0x46524f4e54494552);
        mix(self.beds.len() as u64);
        for (&id, bed) in &self.beds {
            mix(id.into());
            mix(bed.building as u64);
            mix(bed.entered);
            mix(u64::from(bed.born));
            mix(bed.moved_in);
        }
        for count in &self.freight {
            mix(count.collected);
            mix(count.delivered);
            mix(count.lost);
        }
        mix(self.tasks.len() as u64);
        for (&id, task) in &self.tasks {
            mix(id.into());
            mix(task.role as u64);
            mix(task.job as u64);
            mix((u64::from(task.target.0) << 16) | u64::from(task.target.1));
            mix(task.units.into());
        }
        for d in &self.districts {
            mix(d.population as u64);
            mix(d.hall_beds as u64);
            for v in d.incoming {
                mix(v.into());
            }
            mix(d.homes.len() as u64);
            mix(d.project.map_or(0, |p| 1 + p as u64));
            match d.supply {
                None => mix(0),
                Some(CivicSupply::Reserved { store: (x, y) }) => {
                    mix(1);
                    mix((u64::from(x) << 16) | u64::from(y));
                }
                Some(CivicSupply::Carried { worker }) => {
                    mix(2);
                    mix(worker.into());
                }
                Some(CivicSupply::OnSite) => mix(3),
                Some(CivicSupply::Lost) => mix(4),
            }
        }
        mix(self.buildings.len() as u64);
        for b in &self.buildings {
            mix(b.town.into());
            mix((u64::from(b.x) << 16) | u64::from(b.y));
            mix(b.kind as u64);
            mix(b.stage.map_or(0, |s| 1 + s as u64));
            mix(b.ordinal.into());
        }
        mix(self.fields.len() as u64);
        for f in &self.fields {
            mix(f.town.into());
            mix((u64::from(f.x) << 16) | u64::from(f.y));
            mix(f.growth.into());
            mix(f.last_harvest);
        }
        mix(self.lanes.len() as u64);
        for l in &self.lanes {
            mix(l.town.into());
            mix((u64::from(l.from.0) << 48)
                | (u64::from(l.from.1) << 32)
                | (u64::from(l.to.0) << 16)
                | u64::from(l.to.1));
            mix(l.passes.into());
        }
    }
}

impl Civilizations {
    /// A project owns a site only after the culture's physical materials have
    /// been paid. A community lacking one material may spend twice as much of
    /// the other on a timber frame or dry-stone walls.
    pub(super) fn develop(
        &mut self,
        i: usize,
        reserved: u8,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
        plan: Option<&crate::dominion::Plan>,
    ) {
        let t = self.towns[i];
        let capacity = self.housing_capacity(t.id);
        let f = self.frontier.as_mut().unwrap();
        let n = f.districts[i].population;
        let houses = f.districts[i].homes.len();
        let yield_per_farm = if plan.is_some() { 10 } else { 6 };
        if f.districts[i].farms.len() * yield_per_farm < n && t.wood >= 2 {
            if let Some((x, y)) = f.next_lot(t, self.side, true, terrain, plan) {
                self.towns[i].wood -= 2;
                f.claimed.insert((x, y));
                f.districts[i].farms.push(f.fields.len());
                f.fields.push(CivicField {
                    town: t.id,
                    x,
                    y,
                    growth: 0,
                    last_harvest: 0,
                });
            }
        }
        let (wood, stone) = t.culture.house_recipe_for(t.houses);
        let stock = self.towns[i];
        let price = [(wood, stone), (wood + 2 * stone, 0), (0, stone + 2 * wood)]
            .into_iter()
            .find(|&(w, s)| stock.wood >= w && stock.stone >= s);
        // Keep the reserved lot after a carrier dies. The recovered project
        // needs a fresh payment, which may use a different local material.
        let replace = f.districts[i].supply == Some(CivicSupply::Lost);
        let demand = if plan.is_some() {
            n >= capacity && usize::from(stock.food) >= 2 * n
        } else {
            n + 1 >= capacity
        };
        if replace || (self.construction[i].is_none() && demand) {
            if let Some((w, s)) = price {
                let existing = f.districts[i].project;
                let lot = if let Some(index) = existing {
                    let b = f.buildings[index];
                    Some((b.x, b.y))
                } else {
                    f.next_lot(t, self.side, false, terrain, plan)
                };
                if let Some((x, y)) = lot {
                    self.towns[i].wood -= w;
                    self.towns[i].stone -= s;
                    let site = ConstructionSite {
                        target_houses: (houses + 1).min(255) as u8,
                        progress: 0,
                        required: ConstructionSite::REQUIRED_WORK,
                        wood_paid: w,
                        stone_paid: s,
                    };
                    self.construction[i] = Some(site);
                    let store = f.drop_site(t, (x, y), terrain);
                    f.districts[i].supply = Some(CivicSupply::Reserved { store });
                    if existing.is_none() {
                        f.claimed.insert((x, y));
                        f.districts[i].project = Some(f.buildings.len());
                        f.occupancy.push(0);
                        f.buildings.push(CivicBuilding {
                            town: t.id,
                            x,
                            y,
                            kind: CivicBuildingKind::House,
                            stage: Some(site.stage()),
                            ordinal: houses as u32,
                        });
                    }
                    let leader = self.leader(t.id).map_or(0, |l| l.worker_id);
                    self.record_decision(
                        t.id,
                        0,
                        CivicDecisionKind::CommissionedBuild,
                        leader,
                        (houses + 1) as u32,
                    );
                }
            }
        }
        // A newborn starts in the inhabited block with the next open bed.
        if n + usize::from(reserved) >= capacity || usize::from(self.towns[i].food) < 2 * n + 8 {
            return;
        }
        let f = self.frontier.as_ref().unwrap();
        if plan.is_some() && !f.can_grow(i, t, self.tick, terrain) {
            return;
        }
        let Some(home) = f.open_home(i) else {
            return;
        };
        let b = f.buildings[home];
        if !terrain(b.x, b.y).is_some_and(|cell| ground(&cell, t.culture.traits())) {
            return;
        }
        let mut culture = t.culture;
        let mut child = None;
        if self.heritage.is_some() {
            let Some(d) = self.inheritance(t.id, (b.x, b.y), self.tick) else {
                return;
            };
            culture = d.species.culture();
            if culture != t.culture && !terrain(b.x, b.y).is_some_and(|cell| ground(&cell, culture.traits())) {
                return;
            }
            child = Some(d);
        }
        if let Some(id) = self.add_worker(t.id, culture, (b.x, b.y)) {
            if let (Some(h), Some(d)) = (&mut self.heritage, child) {
                h.people.insert(id, d);
            }
            self.frontier
                .as_mut()
                .unwrap()
                .move_in(id, home, self.tick, true);
            self.towns[i].food -= 8;
            self.change_population(i, true);
            if let Some(mut book) = self.households.take() {
                book.welcome(self, id, t.id, self.tick);
                self.households = Some(book);
            }
            self.remember(t.id, 0, EventKind::Birth, id);
        }
    }

    pub(super) fn construct_districts(
        &mut self,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) {
        // A single worker pass serves every active site. Only an assigned
        // builder at the requested tile can accept or deposit materials.
        if self.construction.iter().all(Option::is_none) {
            return;
        }
        let mut arrived = vec![None; self.towns.len()];
        for w in &self.workers {
            if w.hp > 0
                && self
                    .task(w.id)
                    .is_some_and(|a| a.role == CivicRole::Build && a.target == (w.x, w.y))
                && !self.worker_away(w.id)
            {
                arrived[w.town as usize - 1] = Some(w.id);
            }
        }
        for i in 0..self.towns.len() {
            let Some(mut site) = self.construction[i] else {
                continue;
            };
            let f = self.frontier.as_ref().unwrap();
            let Some(index) = f.districts[i].project else {
                continue;
            };
            let b = f.buildings[index];
            let t = self.towns[i];
            if !terrain(b.x, b.y).is_some_and(|cell| ground(&cell, t.culture.traits())) {
                continue;
            }
            let f = self.frontier.as_mut().unwrap();
            match f.districts[i].supply {
                Some(CivicSupply::Reserved { store }) => {
                    if !terrain(store.0, store.1).is_some_and(|c| ground(&c, t.culture.traits())) {
                        let store = f.drop_site(t, (b.x, b.y), terrain);
                        f.districts[i].supply = Some(CivicSupply::Reserved { store });
                    } else if let Some(worker) = arrived[i] {
                        f.districts[i].supply = Some(CivicSupply::Carried { worker });
                        f.tasks.get_mut(&worker).unwrap().target = (b.x, b.y);
                    }
                    continue;
                }
                Some(CivicSupply::Carried { worker }) if arrived[i] == Some(worker) => {
                    f.districts[i].supply = Some(CivicSupply::OnSite);
                }
                Some(CivicSupply::OnSite) => {}
                _ => continue,
            }
            let Some(builder) = arrived[i] else { continue };
            site.progress += 1;
            if site.progress < site.required {
                self.construction[i] = Some(site);
                f.buildings[index].stage = Some(site.stage());
                continue;
            }
            self.construction[i] = None;
            f.districts[i].project = None;
            f.districts[i].supply = None;
            f.districts[i].homes.push(index);
            f.buildings[index].stage = None;
            let count = f.districts[i].homes.len();
            self.towns[i].houses = count.min(255) as u8;
            let extent = distance((b.x, b.y), (t.x, t.y)).min(255) as u8;
            self.towns[i].radius = t.radius.max(extent);
            self.remember(t.id, 0, EventKind::House, count as u32);
            self.record_decision(
                t.id,
                0,
                CivicDecisionKind::CompletedHouse,
                builder,
                count as u32,
            );
        }
    }
}
