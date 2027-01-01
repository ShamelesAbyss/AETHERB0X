//! Private Frontier state. Keep ABJ persistence and CIV1/CIV2 exports independent.
//! A successful decode owns all mutable state and no references into the payload.
//! The parent binds this frame to its admitted journal and simulation clock.
use super::*;
use eidolith::{
    mnemosyne::{
        decode_brain_snapshot, decode_memory_store, encode_brain_snapshot, encode_memory_store,
        MNEMOSYNE_MAX_BYTES,
    },
    nexus::crc32_ieee,
};

mod wire;
pub(crate) use wire::{fields, variants, Reader, Wire};

const MAGIC: &[u8; 4] = b"PCV1";
const DOMINION: &[u8; 4] = b"PCV2";
const MAX_BYTES: usize = 128 * 1024 * 1024;
const MAX_BRAIN: usize = 256;

fields!(AgentHandle {
    world_id,
    index,
    generation
});
fields!(FlightRecord {
    tick,
    state_hash,
    entities,
    sim_us
});
fields!(SlotHistory {
    generations,
    free,
    consistent
});
fields!(Worker {
    id,
    town,
    x,
    y,
    hp,
    job,
    brain
});
fields!(Town {
    id,
    culture,
    x,
    y,
    food,
    wood,
    stone,
    houses,
    residents,
    radius,
    hungry_ticks
});
fields!(ConstructionSite {
    target_houses,
    progress,
    required,
    wood_paid,
    stone_paid
});
fields!(CivicLeader {
    worker_id,
    since_tick
});
fields!(LeadershipEvent {
    tick,
    town,
    previous,
    next
});
fields!(Event {
    tick,
    town,
    other,
    kind,
    value
});
fields!(CivicDecision {
    tick,
    town,
    other,
    kind,
    actor_id,
    value
});
fields!(AccordEvent {
    tick,
    a,
    b,
    kind,
    value
});
fields!(Voyage {
    purpose,
    cargo_food,
    origin,
    destination,
    passenger,
    position,
    phase,
    route,
    cursor,
    blocked
});
fields!(MaritimeEvent {
    purpose,
    cargo_food,
    tick,
    origin,
    destination,
    passenger,
    kind
});

variants!(Culture {0=>Dawnfolk, 1=>Stonekin, 2=>Verdant, 3=>Emberborn, 4=>Mycelial, 5=>Rivetkin});
variants!(Job {0=>Forage, 1=>Fell, 2=>Quarry, 3=>Patrol, 4=>Rest});
variants!(BuildStage {0=>Foundation, 1=>Framing, 2=>Finishing});
variants!(CivicDecisionKind {
    1=>CommissionedBuild, 2=>CompletedHouse, 3=>CompletedWorkshop,
    4=>FortifiedHarbor, 5=>DispatchedCaravan, 6=>DispatchedVoyage,
    7=>DispatchedSiege, 8=>DeclaredDispute, 9=>SignedAlliance,
    10=>SignedTruce, 11=>FortBreached, 12=>RationedStores
});
variants!(Relation {0=>Neutral, 1=>Trade, 2=>War});
variants!(EventKind {0=>Founded, 1=>Birth, 2=>House, 3=>Trade, 4=>War, 5=>Truce, 6=>Strike, 7=>Lost});
variants!(Accord {0=>None, 1=>Truce {until_tick}, 2=>Alliance});
variants!(AccordEventKind {0=>TruceDecreed, 1=>AllianceDecreed, 2=>AllianceDissolved, 3=>TruceExpired, 4=>AlliedAid});
variants!(DisputeCause {1=>SupplyShortage, 2=>ContestedBorder, 3=>RaidRetaliation});
variants!(VoyagePhase {0=>Outbound, 1=>Returning});
variants!(VoyagePurpose {0=>Migration, 1=>Raid, 2=>Supply, 3=>Siege});
variants!(MaritimeKind {0=>Launched, 1=>Blocked, 2=>TurningBack, 3=>Arrived, 4=>Returned, 5=>Delivered, 6=>Reclaimed, 7=>FortBreached, 8=>Lost});

// Only the deterministic seed-derived immutable templates can be recreated.
// CORTEX and MNEMOSYNE use their own native codecs. Store one authoritative
// tail, and restore both the engine recorder and the app observation mirror.
macro_rules! civic_body {
    ($($field:ident),+ $(,)?) => {
        impl Civilizations {
            pub(crate) fn freeze_frontier(&self) -> Option<Vec<u8>> {
                let Self {seed, side, tick, ruleset, templates, cortex, memory, flight, heritage, $($field),+} = self;
                if *ruleset != crate::Ruleset::V020 || !self.is_frontier()
                    || !matches!(side,64 | 96 | 128 | 256)
                    || templates.iter().any(Option::is_none)
                    || !self.slot_history.consistent || cortex.live_agents()!=self.workers.len()
                    || self.flight_history.rows().next_back().copied() != flight.latest()
                { return None; }
                let mut out = Vec::new();
                out.extend_from_slice(if heritage.is_some() { DOMINION } else { MAGIC });
                seed.put(&mut out);
                side.put(&mut out);
                tick.put(&mut out);
                self.state_hash().put(&mut out);
                flight.total_recorded().put(&mut out);
                $($field.put(&mut out);)+
                if let Some(h) = heritage {
                    h.validate(self, *tick)?;
                    h.put(&mut out);
                }
                let memories = encode_memory_store(memory).ok()?;
                put_blob(&mut out, &memories)?;
                for worker in &self.workers {
                    let snap = cortex.snapshot_agent(worker.brain).ok()?;
                    let bytes = encode_brain_snapshot(&snap);
                    if bytes.len()>MAX_BRAIN { return None; }
                    put_blob(&mut out,&bytes)?;
                }
                if out.len()>MAX_BYTES-4 {return None;}
                crc32_ieee(&out).put(&mut out);
                Some(out)
            }

            #[cfg(test)]
            pub(crate) fn thaw_frontier(bytes:&[u8])->Option<Self> {
                Self::thaw_frontier_for_world(bytes, false)
            }

            pub(crate) fn thaw_frontier_for_world(bytes:&[u8], forged: bool)->Option<Self> {
                if !(42..=MAX_BYTES).contains(&bytes.len()){return None;}
                let (body,crc)=bytes.split_at(bytes.len()-4);
                if (!body.starts_with(MAGIC) && !body.starts_with(DOMINION)) || crc!=crc32_ieee(body).to_le_bytes(){return None;}
                let mut r=Reader::new(&body[4..]);
                let seed=u64::get(&mut r)?;
                let side=u16::get(&mut r)?;
                let tick=u64::get(&mut r)?;
                let expected=u64::get(&mut r)?;
                let recorded=u64::get(&mut r)?;
                if !matches!(side,64|96|128|256){return None;}
                let mut owner=Self::new_with_frontier(seed,side,crate::Ruleset::V020,true);
                owner.tick=tick;
                $(owner.$field=Wire::get(&mut r)?;)+
                if forged && !body.starts_with(DOMINION) {return None;}
                owner.validate_frame(forged)?;
                if body.starts_with(DOMINION) {
                    let h = crate::lineage::Heritage::get(&mut r)?;
                    h.validate(&owner, tick)?;
                    owner.heritage = Some(h);
                } else if owner.towns.iter().any(|t| t.culture == Culture::Rivetkin) {
                    return None;
                }
                owner.flight=owner.flight_history.restore_ring(tick,owner.cortex.max_agents())?;
                if recorded!=owner.flight.total_recorded(){return None;}
                owner.read_memory(&mut r)?;
                owner.read_brains(&mut r)?;
                (r.finished() && owner.state_hash()==expected).then_some(owner)
            }
        }
    };
}
civic_body!(
    next_id,
    towns,
    workers,
    slot_history,
    frontier,
    councils,
    fortified,
    fort_hp,
    construction,
    leaders,
    leadership_events,
    decisions,
    events,
    relations,
    accords,
    last_decrees,
    grievances,
    dispute_causes,
    accord_events,
    voyages,
    land_caravans,
    migration,
    maritime_events,
    households,
    flight_history,
);

fn put_blob(out: &mut Vec<u8>, bytes: &[u8]) -> Option<()> {
    if bytes.len().checked_add(out.len())? > MAX_BYTES - 4 {
        return None;
    }
    u32::try_from(bytes.len()).ok()?.put(out);
    out.extend_from_slice(bytes);
    Some(())
}

impl Civilizations {
    pub(crate) fn frontier_binding(&self) -> (u64, u16, u64) {
        (self.seed, self.side, self.tick)
    }

    fn read_memory(&mut self, r: &mut Reader<'_>) -> Option<()> {
        let b = r.blob(MNEMOSYNE_MAX_BYTES)?;
        let memory = decode_memory_store(b).ok()?;
        let x = memory.budget();
        let y = MemoryBudgetConfig::compact();
        if [
            x.working_cap,
            x.spatial_cap,
            x.associative_cap,
            x.episodic_cap,
            x.social_cap,
            x.skill_cap,
            x.max_agents,
        ] != [
            y.working_cap,
            y.spatial_cap,
            y.associative_cap,
            y.episodic_cap,
            y.social_cap,
            y.skill_cap,
            y.max_agents,
        ] || memory
            .iter()
            .any(|(&id, _)| id == 0 || id >= u64::from(self.next_id))
            || encode_memory_store(&memory).ok()? != b
        {
            return None;
        }
        self.memory = memory;
        Some(())
    }

    fn read_brains(&mut self, r: &mut Reader<'_>) -> Option<()> {
        let history = &self.slot_history;
        if !history.consistent
            || history.generations.len() > self.cortex.max_agents()
            || history
                .generations
                .iter()
                .try_fold(1u32, |n, g| n.checked_add(*g))?
                != self.next_id
        {
            return None;
        }
        let mut rows = Vec::with_capacity(self.workers.len());
        for worker in &self.workers {
            let blob = r.blob(MAX_BRAIN)?;
            let snap = decode_brain_snapshot(blob).ok()?;
            let template = usize::try_from(snap.template_tag.checked_sub(1)?).ok()?;
            if snap.stable_agent_id != u64::from(worker.id)
                || snap.completed_steps > self.tick
                || encode_brain_snapshot(&snap) != blob
            {
                return None;
            }
            rows.push((
                worker.brain,
                self.templates.get(template).copied().flatten()?,
                snap,
            ));
        }
        self.cortex
            .restore_frozen_slots(&history.generations, &history.free, &rows)
            .ok()
    }

    fn validate_frame(&self, forged: bool) -> Option<()> {
        let n = self.towns.len();
        let area = usize::from(self.side).pow(2);
        let town = |id: u32| id > 0 && id as usize <= n;
        let on_map = |(x, y): Tile| x < self.side && y < self.side;
        if n > area
            || self.next_id == 0
            || self.workers.len() > self.cortex.max_agents()
            || self.events.len() > MAX_EVENTS
            || self.leadership_events.len() > MAX_LEADERSHIP_EVENTS
            || self.decisions.len() > MAX_DECISIONS
            || self.accord_events.len() > MAX_ACCORD_EVENTS
            || self.maritime_events.len() > MAX_MARITIME_EVENTS
            || [
                self.fortified.len(),
                self.fort_hp.len(),
                self.construction.len(),
                self.leaders.len(),
            ]
            .iter()
            .any(|&m| m != n)
            || !square(&self.relations, n)
            || !square(&self.accords, n)
            || !square(&self.last_decrees, n)
            || !square(&self.grievances, n)
            || !square(&self.dispute_causes, n)
        {
            return None;
        }
        for (i, t) in self.towns.iter().enumerate() {
            if t.id as usize != i + 1
                || !on_map((t.x, t.y))
                || self.fort_hp[i] > FORT_MAX_HP
                || self.construction[i].is_some_and(|p| {
                    p.required != ConstructionSite::REQUIRED_WORK || p.progress >= p.required
                })
                || self.leaders[i].is_some_and(|p| {
                    p.since_tick > self.tick || p.worker_id >= self.next_id || p.worker_id == 0
                })
                || self.grievances[i].iter().any(|&g| g > MAX_GRIEVANCE)
                || self.last_decrees[i]
                    .iter()
                    .flatten()
                    .any(|&when| when > self.tick)
            {
                return None;
            }
        }
        let mut prior = 0;
        for w in &self.workers {
            if w.id <= prior
                || w.id >= self.next_id
                || !town(w.town)
                || !on_map((w.x, w.y))
                || !(1..=100).contains(&w.hp)
                || w.brain.world_id != self.seed
            {
                return None;
            }
            prior = w.id;
        }
        for v in &self.voyages {
            if !town(v.origin)
                || !town(v.destination)
                || v.origin == v.destination
                || v.route.get(v.cursor) != Some(&v.position)
                || (v.phase == VoyagePhase::Outbound && v.cursor + 1 >= v.route.len())
                || v.route.len() > usize::from(MAX_SEA_STEPS) + 1
                || !v.route.iter().copied().all(on_map)
                || v.cargo_food > v.purpose.cargo_food()
                || v.passenger == 0
                || v.passenger >= self.next_id
            {
                return None;
            }
        }
        for c in self.land_caravans.active() {
            if !town(c.origin)
                || !town(c.destination)
                || c.origin == c.destination
                || c.route().get(c.cursor()) != Some(&c.position)
                || (!c.returning && c.cursor() + 1 >= c.route().len())
                || !c.route().iter().copied().all(on_map)
                || c.crew == 0
                || c.crew >= self.next_id
            {
                return None;
            }
        }
        self.councils.validate_checkpoint(self)?;
        self.migration.validate_checkpoint(self)?;
        self.frontier.as_ref()?.validate_checkpoint(self, forged)?;
        Some(())
    }
}

fn square<T>(rows: &[Vec<T>], n: usize) -> bool {
    rows.len() == n && rows.iter().all(|row| row.len() == n)
}

#[cfg(test)]
mod tests;
