//! Experimental standalone civic checkpoint, off ABJ. CIV2 restores bounded
//! frozen native slot allocation history; only the latest flight record is kept.
use super::*;
use eidolith::{
    mnemosyne::{
        decode_brain_snapshot, decode_memory_store, encode_brain_snapshot, encode_memory_store,
    },
    nexus::crc32_ieee,
};

const MAX_BRAIN: usize = 256;
const MAX_MEMORY: usize = 256 * 1024;
const MAX_RESTORE_WORK: u32 = 8192;
const MAX_BYTES: usize = 384 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CivicCheckpointError {
    Invalid,
    UnsupportedHistory,
    NativeCodec,
}
use CivicCheckpointError::{Invalid, NativeCodec, UnsupportedHistory};
type Result<T> = std::result::Result<T, CivicCheckpointError>;

const CULTURES: [Culture; 5] = [
    Culture::Dawnfolk,
    Culture::Stonekin,
    Culture::Verdant,
    Culture::Emberborn,
    Culture::Mycelial,
];
const JOBS: [Job; 5] = [Job::Forage, Job::Fell, Job::Quarry, Job::Patrol, Job::Rest];
const RELS: [Relation; 3] = [Relation::Neutral, Relation::Trade, Relation::War];
const CIVIC: [EventKind; 8] = [
    EventKind::Founded,
    EventKind::Birth,
    EventKind::House,
    EventKind::Trade,
    EventKind::War,
    EventKind::Truce,
    EventKind::Strike,
    EventKind::Lost,
];
const ACCORD: [AccordEventKind; 5] = [
    AccordEventKind::TruceDecreed,
    AccordEventKind::AllianceDecreed,
    AccordEventKind::AllianceDissolved,
    AccordEventKind::TruceExpired,
    AccordEventKind::AlliedAid,
];
const VOYAGE: [VoyagePurpose; 3] = [
    VoyagePurpose::Migration,
    VoyagePurpose::Raid,
    VoyagePurpose::Supply,
];
const PHASE: [VoyagePhase; 2] = [VoyagePhase::Outbound, VoyagePhase::Returning];
const MARITIME: [MaritimeKind; 7] = [
    MaritimeKind::Launched,
    MaritimeKind::Blocked,
    MaritimeKind::TurningBack,
    MaritimeKind::Arrived,
    MaritimeKind::Returned,
    MaritimeKind::Delivered,
    MaritimeKind::Reclaimed,
];

#[derive(Default)]
struct Writer(Vec<u8>);
impl Writer {
    fn u8(&mut self, n: u8) {
        self.0.push(n)
    }
    fn u16(&mut self, n: u16) {
        self.0.extend(n.to_le_bytes())
    }
    fn u32(&mut self, n: u32) {
        self.0.extend(n.to_le_bytes())
    }
    fn u64(&mut self, n: u64) {
        self.0.extend(n.to_le_bytes())
    }
    fn tile(&mut self, p: Tile) {
        self.u16(p.0);
        self.u16(p.1)
    }
    fn blob(&mut self, b: &[u8]) {
        self.u32(b.len() as u32);
        self.0.extend(b)
    }
}
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let head = self.0.get(..n).ok_or(Invalid)?;
        self.0 = &self.0[n..];
        Ok(head)
    }
    fn num<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| Invalid)
    }
    fn u8(&mut self) -> Result<u8> {
        Ok(self.num::<1>()?[0])
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.num()?))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.num()?))
    }
    fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.num()?))
    }
    fn tile(&mut self, side: u16) -> Result<Tile> {
        let p = (self.u16()?, self.u16()?);
        if p.0 >= side || p.1 >= side {
            return Err(Invalid);
        }
        Ok(p)
    }
    fn code<T: Copy>(&mut self, table: &[T]) -> Result<T> {
        table.get(self.u8()? as usize).copied().ok_or(Invalid)
    }
    fn count(&mut self, cap: usize) -> Result<usize> {
        let n = self.u16()? as usize;
        if n > cap {
            return Err(Invalid);
        }
        Ok(n)
    }
    fn blob(&mut self, cap: usize) -> Result<&'a [u8]> {
        let n = self.u32()? as usize;
        if n > cap {
            return Err(Invalid);
        }
        self.take(n)
    }
    fn tick(&mut self, bound: u64) -> Result<u64> {
        let t = self.u64()?;
        if t > bound {
            return Err(Invalid);
        }
        Ok(t)
    }
    fn boolean(&mut self) -> Result<bool> {
        self.code(&[false, true])
    }
    fn town(&mut self, count: usize, zero: bool) -> Result<u32> {
        let n = self.u32()?;
        if (!zero && n == 0) || n as usize > count {
            return Err(Invalid);
        }
        Ok(n)
    }
    fn worker(&mut self, count: usize, zero: bool) -> Result<u32> {
        self.town(count, zero)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Profile {
    Legacy,
    #[cfg(any(test, feature = "private-durable-preview"))]
    Modern,
    #[cfg(any(test, feature = "private-durable-preview"))]
    ModernSiege,
}

impl Profile {
    fn ruleset(self) -> crate::Ruleset {
        match self {
            Self::Legacy => crate::Ruleset::V010,
            #[cfg(any(test, feature = "private-durable-preview"))]
            Self::Modern | Self::ModernSiege => crate::Ruleset::V020,
        }
    }

    fn magic(self, dense: bool) -> &'static [u8; 4] {
        match (self, dense) {
            (Self::Legacy, true) => b"CIV1",
            (Self::Legacy, false) => b"CIV2",
            #[cfg(any(test, feature = "private-durable-preview"))]
            (Self::Modern, true) => b"CVB1",
            #[cfg(any(test, feature = "private-durable-preview"))]
            (Self::Modern, false) => b"CVB2",
            #[cfg(any(test, feature = "private-durable-preview"))]
            (Self::ModernSiege, true) => b"CVB3",
            #[cfg(any(test, feature = "private-durable-preview"))]
            (Self::ModernSiege, false) => b"CVB4",
        }
    }
}

#[cfg(any(test, feature = "private-durable-preview"))]
const MAX_V020_FLIGHT: usize = 16 * 1024;

impl Civilizations {
    fn checkpoint_dense(&self) -> bool {
        self.next_id as usize == self.workers.len() + 1
            && self.cortex.live_agents() == self.workers.len()
            && self.workers.iter().enumerate().all(|(i, w)| {
                w.id as usize == i + 1
                    && w.brain.index as usize == i
                    && w.brain.generation == 1
                    && w.hp > 0
            })
    }

    /// CIV1 preserves the dense encoding. CIV2 adds bounded Cortex slot history
    /// for a frozen profile. Neither version is an ABJ world save.
    pub fn encode_civic_checkpoint(&self) -> Result<Vec<u8>> {
        // CIV1/CIV2 predate native land caravans. Never reopen an away
        // worker as idle or discard a paid journey's ledger.
        if self.has_caravan_history() {
            return Err(UnsupportedHistory);
        }
        self.encode_civic_substrate()
    }

    // A trusted CVC1 proof can bind the preexisting civic substrate without
    // letting the old public standalone codec omit the active trade owner.
    pub(super) fn encode_civic_substrate(&self) -> Result<Vec<u8>> {
        // There is no staged typed migrant owner/witness. Even the detached
        // caravan substrate path must not hide a paid civic migration.
        if self.ruleset != crate::Ruleset::V010
            || self.has_migration_history()
            || self.construction.iter().any(Option::is_some)
            || self
                .fortified
                .iter()
                .zip(&self.fort_hp)
                .any(|(&fort, &hp)| hp != if fort { FORT_MAX_HP } else { 0 })
            || self
                .voyages
                .iter()
                .any(|v| v.purpose == VoyagePurpose::Siege)
            || self.maritime_events.iter().any(|e| {
                e.purpose == VoyagePurpose::Siege
                    || matches!(e.kind, MaritimeKind::FortBreached | MaritimeKind::Lost)
            })
        {
            return Err(UnsupportedHistory);
        }
        self.encode_civic_body(Profile::Legacy)
    }

    #[cfg(any(test, feature = "private-durable-preview"))]
    fn encode_modern_civic_base_for_test(&self) -> Result<Vec<u8>> {
        // No app installer or old public codec can invoke this path. Any
        // unsupported journey ledger is a refusal, not an omitted worker.
        if self.ruleset != crate::Ruleset::V020
            || self.has_migration_history()
            || self.has_caravan_history()
            || !self.voyages.is_empty()
            || !self.maritime_events.is_empty()
        {
            return Err(UnsupportedHistory);
        }
        self.encode_civic_body(Profile::Modern)
    }

    #[cfg(any(test, feature = "private-durable-preview"))]
    pub(crate) fn encode_modern_siege_for_test(&self) -> Result<Vec<u8>> {
        if self.ruleset != crate::Ruleset::V020
            || self.has_migration_history()
            || self.has_caravan_history()
            || self
                .voyages
                .iter()
                .any(|v| v.purpose != VoyagePurpose::Siege)
            || self
                .maritime_events
                .iter()
                .any(|e| e.purpose != VoyagePurpose::Siege)
        {
            return Err(UnsupportedHistory);
        }
        // A detached cross-owner consistency gate, not authorization or
        // proof of pre-debit balances. Expired history fails closed.
        for voyage in &self.voyages {
            if !self.maritime_events.iter().any(|r| {
                r.kind == MaritimeKind::Launched
                    && (r.origin, r.destination, r.passenger)
                        == (voyage.origin, voyage.destination, voyage.passenger)
            }) {
                return Err(UnsupportedHistory);
            }
        }
        for r in self
            .maritime_events
            .iter()
            .filter(|r| r.kind == MaritimeKind::Launched)
        {
            if !self.decisions.iter().any(|d| {
                d.kind == CivicDecisionKind::DispatchedSiege
                    && (d.tick, d.town, d.other, d.actor_id)
                        == (r.tick, r.origin, r.destination, r.passenger)
                    && d.value == u32::from(SIEGE_WOOD + SIEGE_STONE)
            }) {
                return Err(UnsupportedHistory);
            }
        }
        for r in &self.maritime_events {
            if !self.maritime_events.iter().any(|launch| {
                launch.kind == MaritimeKind::Launched
                    && launch.tick <= r.tick
                    && (launch.origin, launch.destination, launch.passenger)
                        == (r.origin, r.destination, r.passenger)
            }) {
                return Err(UnsupportedHistory);
            }
        }
        self.encode_civic_body(Profile::ModernSiege)
    }

    fn encode_civic_body(&self, profile: Profile) -> Result<Vec<u8>> {
        let dense = self.checkpoint_dense();
        if !self.slot_history.consistent || self.next_id.saturating_sub(1) > MAX_RESTORE_WORK {
            return Err(UnsupportedHistory);
        }
        let mut w = Writer(profile.magic(dense).to_vec());
        w.u64(self.seed);
        w.u16(self.side);
        w.u64(self.tick);
        w.u32(self.next_id);
        w.u16(self.towns.len() as u16);
        for (i, t) in self.towns.iter().enumerate() {
            w.u32(t.id);
            w.u8(t.culture as u8);
            w.tile((t.x, t.y));
            for n in [t.food, t.wood, t.stone, t.hungry_ticks] {
                w.u16(n)
            }
            for n in [t.houses, t.residents, t.radius, u8::from(self.fortified[i])] {
                w.u8(n)
            }
            let leader = self.leaders[i];
            w.u32(leader.map_or(0, |a| a.worker_id));
            w.u64(leader.map_or(0, |a| a.since_tick));
        }
        for a in 0..self.towns.len() {
            for b in a + 1..self.towns.len() {
                w.u8(self.relations[a][b] as u8);
                match self.accords[a][b] {
                    Accord::None => w.u8(0),
                    Accord::Truce { until_tick } => {
                        w.u8(1);
                        w.u64(until_tick);
                    }
                    Accord::Alliance => w.u8(2),
                }
                w.u8(u8::from(self.last_decrees[a][b].is_some()));
                if let Some(t) = self.last_decrees[a][b] {
                    w.u64(t);
                }
                w.u16(self.grievances[a][b]);
                w.u16(self.grievances[b][a]);
            }
        }
        if !dense {
            w.u16(self.slot_history.generations.len() as u16);
            for &generation in &self.slot_history.generations {
                w.u32(generation);
            }
            w.u16(self.slot_history.free.len() as u16);
            for &slot in &self.slot_history.free {
                w.u32(slot);
            }
        }
        w.u16(self.workers.len() as u16);
        for actor in &self.workers {
            w.u32(actor.id);
            w.u32(actor.town);
            w.tile((actor.x, actor.y));
            w.u16(actor.hp);
            w.u8(actor.job as u8);
            if !dense {
                w.u32(actor.brain.index);
            }
            let brain = self
                .cortex
                .snapshot_agent(actor.brain)
                .map_err(|_| NativeCodec)?;
            if brain.mode != ControllerMode::FrozenInference
                || !brain.weight_deltas.is_empty()
                || !brain.eligibility_traces.is_empty()
            {
                return Err(UnsupportedHistory);
            }
            let brain = encode_brain_snapshot(&brain);
            if brain.len() > MAX_BRAIN {
                return Err(NativeCodec);
            }
            w.blob(&brain);
        }
        let memories = encode_memory_store(&self.memory).map_err(|_| NativeCodec)?;
        if memories.len() > MAX_MEMORY {
            return Err(NativeCodec);
        }
        w.blob(&memories);
        #[cfg(any(test, feature = "private-durable-preview"))]
        let native_siege = profile == Profile::ModernSiege;
        #[cfg(not(any(test, feature = "private-durable-preview")))]
        let native_siege = false;
        w.u16(if native_siege {
            0
        } else {
            self.voyages.len() as u16
        });
        for v in self.voyages.iter().filter(|_| !native_siege) {
            w.u8(v.purpose as u8);
            w.u16(v.cargo_food);
            w.u32(v.origin);
            w.u32(v.destination);
            w.u32(v.passenger);
            w.tile(v.position);
            w.u8(v.phase as u8);
            w.u8(v.cursor as u8);
            w.u8(v.blocked);
            w.u16(v.route.len() as u16);
            for p in &v.route {
                w.tile(*p);
            }
        }
        w.u16(self.events.len() as u16);
        for e in &self.events {
            w.u64(e.tick);
            w.u32(e.town);
            w.u32(e.other);
            w.u8(e.kind as u8);
            w.u32(e.value);
        }
        w.u16(self.accord_events.len() as u16);
        for e in &self.accord_events {
            w.u64(e.tick);
            w.u32(e.a);
            w.u32(e.b);
            w.u8(e.kind as u8);
            w.u64(e.value);
        }
        w.u16(self.leadership_events.len() as u16);
        for e in &self.leadership_events {
            w.u64(e.tick);
            w.u32(e.town);
            w.u32(e.previous.unwrap_or(0));
            w.u32(e.next.unwrap_or(0));
        }
        w.u16(if native_siege {
            0
        } else {
            self.maritime_events.len() as u16
        });
        for e in self.maritime_events.iter().filter(|_| !native_siege) {
            w.u64(e.tick);
            w.u32(e.origin);
            w.u32(e.destination);
            w.u32(e.passenger);
            w.u8(e.purpose as u8);
            w.u8(e.kind as u8);
            w.u16(e.cargo_food);
        }
        if let Some(f) = self.flight.latest() {
            w.u8(1);
            w.u64(f.tick);
            w.u64(f.state_hash);
            w.u32(f.entities);
            w.u32(f.sim_us);
        } else {
            w.u8(0);
        }
        #[cfg(any(test, feature = "private-durable-preview"))]
        if matches!(profile, Profile::Modern | Profile::ModernSiege) {
            // Every accepted modern body carries both subowners. Missing or
            // truncated extras cannot become a partially restored civ.
            let extension = staged_civic_v020::capture(self).map_err(|_| UnsupportedHistory)?;
            let flight = self
                .encode_civic_flight_history()
                .map_err(|_| UnsupportedHistory)?;
            if flight.len() > MAX_V020_FLIGHT {
                return Err(UnsupportedHistory);
            }
            w.blob(&extension);
            w.blob(&flight);
            if native_siege {
                let siege = staged_siege_custody::capture(self).map_err(|_| UnsupportedHistory)?;
                w.blob(&siege);
            }
        }
        if w.0.len() + 4 > MAX_BYTES {
            return Err(Invalid);
        }
        w.u32(crc32_ieee(&w.0));
        Ok(w.0)
    }

    pub fn decode_civic_checkpoint(bytes: &[u8], seed: u64, side: u16, tick: u64) -> Result<Self> {
        Self::decode_civic_body(bytes, seed, side, tick, Profile::Legacy)
    }

    #[cfg(test)]
    fn decode_modern_civic_base_for_test(
        bytes: &[u8],
        seed: u64,
        side: u16,
        tick: u64,
    ) -> Result<Self> {
        Self::decode_civic_body(bytes, seed, side, tick, Profile::Modern)
    }

    #[cfg(any(test, feature = "private-durable-preview"))]
    pub(crate) fn decode_modern_siege_for_test(
        bytes: &[u8],
        seed: u64,
        side: u16,
        tick: u64,
    ) -> Result<Self> {
        Self::decode_civic_body(bytes, seed, side, tick, Profile::ModernSiege)
    }

    fn decode_civic_body(
        bytes: &[u8],
        seed: u64,
        side: u16,
        tick: u64,
        profile: Profile,
    ) -> Result<Self> {
        if !(10..=MAX_BYTES).contains(&bytes.len()) || (!(16..=128).contains(&side) && side != 256)
        {
            return Err(Invalid);
        }
        let (body, crc) = bytes.split_at(bytes.len() - 4);
        if crc32_ieee(body).to_le_bytes() != crc {
            return Err(Invalid);
        }
        let mut r = Reader(body);
        let magic = r.take(4)?;
        let recycled = if magic == profile.magic(true) {
            false
        } else if magic == profile.magic(false) {
            true
        } else {
            return Err(Invalid);
        };
        if r.u64()? != seed || r.u16()? != side || r.u64()? != tick {
            return Err(Invalid);
        }
        let mut out = Self::new_with_ruleset(seed, side, profile.ruleset());
        out.tick = tick;
        out.next_id = r.u32()?;
        let n = r.count(MAX_TOWNS)?;
        for i in 0..n {
            let id = r.town(n, false)?;
            let culture = r.code(&CULTURES)?;
            let (x, y) = r.tile(side)?;
            let [food, wood, stone, hungry_ticks] = [r.u16()?, r.u16()?, r.u16()?, r.u16()?];
            let [houses, residents, radius] = [r.u8()?, r.u8()?, r.u8()?];
            if id as usize != i + 1
                || [food, wood, stone].into_iter().any(|s| s > MAX_STOCK)
                || !(1..=4).contains(&houses)
                || residents > houses * 4
                || !(3..=8).contains(&radius)
                || out.towns.iter().any(|v| distance((x, y), (v.x, v.y)) < 6)
            {
                return Err(Invalid);
            }
            out.fortified[i] = r.boolean()?;
            out.fort_hp[i] = if out.fortified[i] { FORT_MAX_HP } else { 0 };
            let worker_id = r.worker(MAX_WORKERS, true)?;
            let since_tick = r.tick(tick)?;
            if worker_id == 0 && since_tick != 0 {
                return Err(Invalid);
            }
            out.leaders[i] = (worker_id != 0).then_some(CivicLeader {
                worker_id,
                since_tick,
            });
            out.towns.push(Town {
                id,
                culture,
                x,
                y,
                food,
                wood,
                stone,
                hungry_ticks,
                houses,
                residents,
                radius,
            });
        }
        for a in 0..n {
            for b in a + 1..n {
                let rel = r.code(&RELS)?;
                let accord = match r.u8()? {
                    0 => Accord::None,
                    1 => {
                        let until_tick = r.u64()?;
                        if until_tick > tick.saturating_add(TRUCE_TICKS) {
                            return Err(Invalid);
                        }
                        Accord::Truce { until_tick }
                    }
                    2 => Accord::Alliance,
                    _ => return Err(Invalid),
                };
                let decree = r.boolean()?.then(|| r.tick(tick)).transpose()?;
                let [ab, ba] = [r.u16()?, r.u16()?];
                if ab > MAX_GRIEVANCE
                    || ba > MAX_GRIEVANCE
                    || (rel == Relation::War && accord != Accord::None)
                {
                    return Err(Invalid);
                }
                out.relations[a][b] = rel;
                out.relations[b][a] = rel;
                out.accords[a][b] = accord;
                out.accords[b][a] = accord;
                out.last_decrees[a][b] = decree;
                out.last_decrees[b][a] = decree;
                out.grievances[a][b] = ab;
                out.grievances[b][a] = ba;
            }
        }
        let history = if recycled {
            let slots = r.count(MAX_WORKERS)?;
            let mut generations = Vec::with_capacity(slots);
            let mut attempts = 0u32;
            for _ in 0..slots {
                let g = r.u32()?;
                if g == 0 {
                    return Err(Invalid);
                }
                attempts = attempts
                    .checked_add(g)
                    .filter(|&v| v <= MAX_RESTORE_WORK)
                    .ok_or(UnsupportedHistory)?;
                generations.push(g);
            }
            if attempts.checked_add(1) != Some(out.next_id) {
                return Err(Invalid);
            }
            let mut free = Vec::new();
            for _ in 0..r.count(slots)? {
                let index = r.u32()?;
                if index as usize >= slots || free.contains(&index) {
                    return Err(Invalid);
                }
                free.push(index);
            }
            Some(SlotHistory {
                generations,
                free,
                consistent: true,
            })
        } else {
            None
        };
        let workers = r.count(MAX_WORKERS)?;
        let last_issued = out.next_id.checked_sub(1).ok_or(Invalid)? as usize;
        if let Some(h) = &history {
            if h.generations.len() - h.free.len() != workers {
                return Err(Invalid);
            }
        } else if last_issued != workers {
            return Err(UnsupportedHistory);
        }
        let mut snapshots = Vec::with_capacity(workers);
        let mut previous = 0;
        let mut totals = [0u8; MAX_TOWNS];
        for i in 0..workers {
            let id = r.worker(last_issued, false)?;
            let town = r.town(n, false)?;
            let (x, y) = r.tile(side)?;
            let hp = r.u16()?;
            let job = r.code(&JOBS)?;
            let slot = if recycled { r.u32()? as usize } else { i };
            if id <= previous || (!recycled && id as usize != i + 1) || !(1..=100).contains(&hp) {
                return Err(Invalid);
            }
            previous = id;
            if let Some(h) = &history {
                if slot >= h.generations.len()
                    || h.free.contains(&(slot as u32))
                    || snapshots.iter().any(|(_, idx, _, _)| *idx == slot)
                {
                    return Err(Invalid);
                }
            }
            let bytes = r.blob(MAX_BRAIN)?;
            let snap = decode_brain_snapshot(bytes).map_err(|_| NativeCodec)?;
            if snap.stable_agent_id != u64::from(id)
                || snap.mode != ControllerMode::FrozenInference
                || !snap.weight_deltas.is_empty()
                || !snap.eligibility_traces.is_empty()
                || snap.hidden_state.len() != 6
                || snap.last_inputs.len() != 8
                || snap.last_outputs.len() != 5
                || snap.last_available_mask.len() != 5
                || snap.completed_steps > tick
                || encode_brain_snapshot(&snap) != bytes
            {
                return Err(Invalid);
            }
            let tag = snap.template_tag.checked_sub(1).ok_or(Invalid)?;
            let ix = usize::try_from(tag).map_err(|_| Invalid)?;
            let tmpl = out.templates.get(ix).copied().flatten().ok_or(Invalid)?;
            let count = &mut totals[town as usize - 1];
            *count = count.checked_add(1).ok_or(Invalid)?;
            snapshots.push(((id, town, x, y, hp, job), slot, tmpl, snap));
        }
        let template0 = out.templates[0].ok_or(NativeCodec)?;
        let handles = if let Some(history) = history {
            let mut handles = Vec::with_capacity(history.generations.len());
            for (index, &generation) in history.generations.iter().enumerate() {
                let member = snapshots.iter().find(|(_, slot, _, _)| *slot == index);
                let mut final_handle = None;
                for g in 1..=generation {
                    let next =
                        if let (true, Some((_, _, tmpl, snap))) = (g == generation, member) {
                            out.cortex.restore_agent(*tmpl, snap)
                        } else {
                            out.cortex.create_agent(
                                template0,
                                0,
                                ControllerMode::FrozenInference,
                                false,
                                0,
                                0.0,
                            )
                        }
                        .map_err(|_| NativeCodec)?;
                    if next.index as usize != index || next.generation != g {
                        return Err(NativeCodec);
                    }
                    if g == generation {
                        final_handle = Some(next);
                    } else {
                        out.cortex.destroy_agent(next).map_err(|_| NativeCodec)?;
                    }
                }
                handles.push(final_handle.ok_or(NativeCodec)?);
            }
            for &index in &history.free {
                out.cortex
                    .destroy_agent(handles[index as usize])
                    .map_err(|_| NativeCodec)?;
            }
            out.slot_history = history;
            handles
        } else {
            snapshots
                .iter()
                .map(|(_, _, tmpl, snap)| {
                    let h = out
                        .cortex
                        .restore_agent(*tmpl, snap)
                        .map_err(|_| NativeCodec)?;
                    out.slot_history.acquired(h);
                    Ok(h)
                })
                .collect::<Result<Vec<_>>>()?
        };
        for ((id, town, x, y, hp, job), slot, _, _) in snapshots {
            out.workers.push(Worker {
                id,
                town,
                x,
                y,
                hp,
                job,
                brain: handles[slot],
            });
        }
        for (i, t) in out.towns.iter().enumerate() {
            if totals[i] != t.residents
                || out.leaders[i].is_some_and(|l| {
                    out.workers
                        .iter()
                        .find(|w| w.id == l.worker_id)
                        .map_or(true, |w| w.town != t.id)
                })
            {
                return Err(Invalid);
            }
        }
        let memory = r.blob(MAX_MEMORY)?;
        out.memory = decode_memory_store(memory).map_err(|_| NativeCodec)?;
        let budget = out.memory.budget();
        let compact = MemoryBudgetConfig::compact();
        if [
            budget.working_cap,
            budget.spatial_cap,
            budget.associative_cap,
            budget.episodic_cap,
            budget.social_cap,
            budget.skill_cap,
            budget.max_agents,
        ] != [
            compact.working_cap,
            compact.spatial_cap,
            compact.associative_cap,
            compact.episodic_cap,
            compact.social_cap,
            compact.skill_cap,
            compact.max_agents,
        ] || out
            .memory
            .iter()
            .any(|(&id, _)| id == 0 || id > last_issued as u64)
            || encode_memory_store(&out.memory).map_err(|_| NativeCodec)? != memory
        {
            return Err(Invalid);
        }
        for _ in 0..r.count(MAX_VOYAGES)? {
            let purpose = r.code(&VOYAGE)?;
            let cargo_food = r.u16()?;
            let origin = r.town(n, false)?;
            let destination = r.town(n, false)?;
            let passenger = r.worker(last_issued, false)?;
            let position = r.tile(side)?;
            let phase = r.code(&PHASE)?;
            let cursor = r.u8()? as usize;
            let blocked = r.u8()?;
            let len = r.count(usize::from(MAX_SEA_STEPS) + 1)?;
            let route = (0..len).map(|_| r.tile(side)).collect::<Result<Vec<_>>>()?;
            let [first, last] = [
                out.towns[origin as usize - 1],
                out.towns[destination as usize - 1],
            ];
            let crew = *out
                .workers
                .iter()
                .find(|w| w.id == passenger)
                .ok_or(Invalid)?;
            if origin == destination
                || crew.town != origin
                || (crew.x, crew.y) != position
                || len < 3
                || route.get(cursor) != Some(&position)
                || route.first() != Some(&(first.x, first.y))
                || route.last() != Some(&(last.x, last.y))
                || route
                    .iter()
                    .enumerate()
                    .any(|(i, &p)| route[..i].contains(&p))
                || route.windows(2).any(|pair| distance(pair[0], pair[1]) != 1)
                || out.voyages.iter().any(|v| {
                    [v.origin, v.destination].contains(&origin)
                        || [v.origin, v.destination].contains(&destination)
                })
                || (phase == VoyagePhase::Outbound && cursor == len - 1)
                || (purpose != VoyagePurpose::Supply && (cargo_food != 0 || cursor == len - 1))
                || (purpose == VoyagePurpose::Supply
                    && (if phase == VoyagePhase::Outbound {
                        cargo_food != SUPPLY_FOOD
                    } else {
                        ![0, SUPPLY_FOOD].contains(&cargo_food)
                    }))
                || (purpose == VoyagePurpose::Migration && first.culture != last.culture)
            {
                return Err(Invalid);
            }
            out.voyages.push(Voyage {
                purpose,
                cargo_food,
                origin,
                destination,
                passenger,
                position,
                phase,
                route,
                cursor,
                blocked,
            });
        }
        for _ in 0..r.count(MAX_EVENTS)? {
            let e = Event {
                tick: r.tick(tick)?,
                town: r.town(n, false)?,
                other: r.town(n, true)?,
                kind: r.code(&CIVIC)?,
                value: r.u32()?,
            };
            if out.events.back().is_some_and(|old| old.tick > e.tick)
                || (e.kind == EventKind::Lost && !recycled)
            {
                return Err(Invalid);
            }
            out.events.push_back(e);
        }
        for _ in 0..r.count(MAX_ACCORD_EVENTS)? {
            let e = AccordEvent {
                tick: r.tick(tick)?,
                a: r.town(n, false)?,
                b: r.town(n, false)?,
                kind: r.code(&ACCORD)?,
                value: r.u64()?,
            };
            if out
                .accord_events
                .back()
                .is_some_and(|old| old.tick > e.tick)
                || e.a == e.b
            {
                return Err(Invalid);
            }
            out.accord_events.push_back(e);
        }
        for _ in 0..r.count(MAX_LEADERSHIP_EVENTS)? {
            let tick = r.tick(tick)?;
            let town = r.town(n, false)?;
            let previous = r.worker(last_issued, true)?;
            let next = r.worker(last_issued, true)?;
            let e = LeadershipEvent {
                tick,
                town,
                previous: (previous != 0).then_some(previous),
                next: (next != 0).then_some(next),
            };
            if out
                .leadership_events
                .back()
                .is_some_and(|old| old.tick > e.tick)
                || previous == next
            {
                return Err(Invalid);
            }
            out.leadership_events.push_back(e);
        }
        for _ in 0..r.count(MAX_MARITIME_EVENTS)? {
            let e = MaritimeEvent {
                tick: r.tick(tick)?,
                origin: r.town(n, false)?,
                destination: r.town(n, false)?,
                passenger: r.worker(last_issued, false)?,
                purpose: r.code(&VOYAGE)?,
                kind: r.code(&MARITIME)?,
                cargo_food: r.u16()?,
            };
            let cargo = [0, SUPPLY_FOOD].contains(&e.cargo_food);
            if out
                .maritime_events
                .back()
                .is_some_and(|old| old.tick > e.tick)
                || e.origin == e.destination
                || !cargo
                || (e.purpose != VoyagePurpose::Supply
                    && (e.cargo_food != 0
                        || matches!(e.kind, MaritimeKind::Delivered | MaritimeKind::Reclaimed)))
                || (e.purpose == VoyagePurpose::Supply
                    && matches!(
                        e.kind,
                        MaritimeKind::Launched | MaritimeKind::Delivered | MaritimeKind::Reclaimed
                    )
                    && e.cargo_food != SUPPLY_FOOD)
            {
                return Err(Invalid);
            }
            out.maritime_events.push_back(e);
        }
        if r.boolean()? {
            let f = FlightRecord {
                tick: r.tick(tick)?,
                state_hash: r.u64()?,
                entities: r.u32()?,
                sim_us: r.u32()?,
            };
            if f.entities as usize > MAX_WORKERS || f.sim_us != 0 {
                return Err(Invalid);
            }
            out.flight.record(f);
        }
        let canonical = match profile {
            Profile::Legacy => out.encode_civic_checkpoint()?,
            #[cfg(any(test, feature = "private-durable-preview"))]
            Profile::Modern | Profile::ModernSiege => {
                if !out.voyages.is_empty() || !out.maritime_events.is_empty() {
                    return Err(UnsupportedHistory);
                }
                let extension = r.blob(staged_civic_v020::MAX_BYTES)?;
                let flight = r.blob(MAX_V020_FLIGHT)?;
                staged_civic_v020::install_fixture(extension, &mut out).map_err(|_| Invalid)?;
                out.restore_civic_flight_history(flight)
                    .map_err(|_| Invalid)?;
                if profile == Profile::ModernSiege {
                    let siege = r.blob(staged_siege_custody::MAX_BYTES)?;
                    staged_siege_custody::transplant(siege, &mut out).map_err(|_| Invalid)?;
                    out.encode_modern_siege_for_test()?
                } else {
                    out.encode_modern_civic_base_for_test()?
                }
            }
        };
        if !r.0.is_empty() || canonical != bytes {
            return Err(Invalid);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn terrain(x: u16, y: u16) -> Option<EntropyCell> {
        ((4..=16).contains(&x) && (8..=14).contains(&y)).then(|| {
            let sea = (7..=11).contains(&x);
            EntropyCell {
                material: if sea {
                    EntropyMaterial::Sand
                } else {
                    EntropyMaterial::Soil
                },
                water_mu: if sea { 640 } else { 0 },
                vegetation_mu: if sea { 0 } else { 800 },
                ..Default::default()
            }
        })
    }
    #[test]
    fn modern_cold_base_restores_paid_active_and_terminal_siege_in_one_transaction() {
        let terrain = |x, y| {
            Some(EntropyCell {
                material: EntropyMaterial::Soil,
                soil_moisture_mu: 300,
                water_mu: u32::from(y == 16 && (11..=15).contains(&x)) * 400,
                ..Default::default()
            })
        };
        let mut hot = Civilizations::new_with_ruleset(77, 32, crate::Ruleset::V020);
        assert_eq!(hot.found(Culture::Emberborn, 10, 16, terrain), Some(1));
        assert_eq!(hot.found(Culture::Verdant, 16, 16, terrain), Some(2));
        // Controlled treasury/war fixture followed by actual native paid launch.
        hot.towns[0].food = 80;
        hot.towns[0].wood = 20;
        hot.towns[0].stone = 20;
        hot.towns[1].food = 80;
        hot.towns[1].wood = FORT_WOOD_COST;
        hot.towns[1].stone = FORT_STONE_COST;
        hot.build_fort(2, terrain).unwrap();
        hot.grievances[0][1] = 80;
        hot.grievances[1][0] = 80;
        hot.relations[0][1] = Relation::War;
        hot.relations[1][0] = Relation::War;
        hot.launch_siege(1, 2, terrain).unwrap();
        assert_eq!(
            (hot.towns[0].food, hot.towns[0].wood, hot.towns[0].stone),
            (80 - SIEGE_FOOD, 20 - SIEGE_WOOD, 20 - SIEGE_STONE)
        );
        hot.step(1, terrain);
        let voyage = &hot.voyages()[0];
        assert_eq!((voyage.cursor, voyage.position), (1, (11, 16)));
        let crew = voyage.passenger;
        assert_eq!(
            hot.encode_modern_civic_base_for_test(),
            Err(UnsupportedHistory)
        );
        assert_eq!(hot.encode_civic_checkpoint(), Err(UnsupportedHistory));

        let decode = |bytes: &[u8], tick| {
            Civilizations::decode_civic_body(bytes, 77, 32, tick, Profile::ModernSiege)
        };
        let bytes = hot.encode_modern_siege_for_test().unwrap();
        assert_eq!(&bytes[..4], b"CVB3");
        assert!(Civilizations::decode_civic_checkpoint(&bytes, 77, 32, 1).is_err());
        assert!(Civilizations::decode_modern_civic_base_for_test(&bytes, 77, 32, 1).is_err());
        assert!(decode(&bytes, 2).is_err());
        let mut corrupt = bytes.clone();
        let svx = corrupt.windows(4).rposition(|w| w == b"SVX1").unwrap();
        corrupt[svx + 4] ^= 1; // SVX binding failure despite valid outer CRC.
        let trailer = corrupt.len() - 4;
        let checksum = crc32_ieee(&corrupt[..trailer]);
        corrupt[trailer..].copy_from_slice(&checksum.to_le_bytes());
        assert!(decode(&corrupt, 1).is_err());

        let mut cold = decode(&bytes, 1).unwrap();
        assert_eq!(cold.encode_modern_siege_for_test().unwrap(), bytes);
        assert_eq!(cold.voyages(), hot.voyages());
        assert_eq!(cold.towns(), hot.towns());
        assert_eq!(cold.state_hash(), hot.state_hash());
        let mut saw_return = false;
        for tick in 2..=16 {
            hot.step(tick, terrain);
            cold.step(tick, terrain);
            assert_eq!(cold.workers(), hot.workers());
            assert_eq!(cold.towns(), hot.towns());
            assert_eq!(cold.state_hash(), hot.state_hash());
            assert_eq!(
                cold.encode_modern_siege_for_test().unwrap(),
                hot.encode_modern_siege_for_test().unwrap()
            );
            // Reopen the actual returning cursor at the far harbor, not
            // just the original outbound launch record.
            if !saw_return
                && hot
                    .voyages()
                    .first()
                    .is_some_and(|v| v.phase == VoyagePhase::Returning)
            {
                let returning = hot.encode_modern_siege_for_test().unwrap();
                cold = decode(&returning, tick).unwrap();
                assert_eq!(cold.voyages(), hot.voyages());
                saw_return = true;
            }
        }
        assert!(saw_return);
        assert!(hot.fort_hp(2) < FORT_MAX_HP);
        assert!(hot
            .maritime_events()
            .any(|e| e.passenger == crew && e.kind == MaritimeKind::Returned));
        assert!(hot.voyages().is_empty());
        let terminal = hot.encode_modern_siege_for_test().unwrap();
        assert_eq!(
            decode(&terminal, 16)
                .unwrap()
                .encode_modern_siege_for_test()
                .unwrap(),
            terminal
        );
    }

    #[test]
    fn modern_128_civic_base_reopens_allocated_brains_memories_and_measured_ledger() {
        use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyWorld};
        use std::cell::RefCell;
        const SEED: u64 = 5013;
        const SIDE: u16 = 128;
        let mut sites = EntropyWorld::new(
            128,
            128,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        let timber = EntropyCell {
            material: EntropyMaterial::Timber,
            vegetation_mu: 800,
            fuel_mu: 800,
            soil_moisture_mu: 400,
            ..Default::default()
        };
        for y in 119..128 {
            for x in 107..128 {
                sites.set_cell(x, y, timber).unwrap();
            }
        }
        let mut hot = Civilizations::new_with_ruleset(SEED, SIDE, crate::Ruleset::V020);
        let terrain = |x, y| sites.get_cell(i32::from(x), i32::from(y));
        assert_eq!(hot.found(Culture::Stonekin, 115, 125, terrain), Some(1));
        assert_eq!(hot.found(Culture::Verdant, 127, 127, terrain), Some(2));
        assert_eq!(hot.decree(1, 2, Decree::Alliance), Ok(()));
        let mut warm_ground = sites;
        let step = |c: &mut Civilizations, ground: &mut EntropyWorld, tick| {
            let surface = RefCell::new(ground);
            c.step_measured(
                tick,
                |x, y| surface.borrow().get_cell(i32::from(x), i32::from(y)),
                |_| crate::industry::Equipment::default(),
                |x, y, job, amount| {
                    crate::harvest_real(&mut surface.borrow_mut(), x, y, job, amount)
                },
            );
        };

        // Actual native work and memory at the far edge. Flood the second
        // township's bounded refuge so its original brains retire normally.
        let flood = EntropyCell {
            water_mu: 640,
            ..timber
        };
        for y in 124..128 {
            for x in 124..128 {
                warm_ground.set_cell(x, y, flood).unwrap();
            }
        }
        for tick in 1..=16 {
            step(&mut hot, &mut warm_ground, tick);
        }
        assert_eq!(hot.towns()[1].residents, 0);
        assert!(hot
            .events()
            .any(|e| e.town == 2 && e.kind == EventKind::Lost));
        assert!(hot.towns()[0].food > 18);
        assert!(hot.memory.iter().next().is_some());
        assert!(hot
            .decisions()
            .any(|e| e.kind == CivicDecisionKind::SignedAlliance));
        let bytes = hot.encode_modern_civic_base_for_test().unwrap();
        assert_eq!(&bytes[..4], b"CVB2");
        assert_eq!(hot.encode_civic_checkpoint(), Err(UnsupportedHistory));
        assert!(matches!(
            Civilizations::decode_civic_checkpoint(&bytes, SEED, SIDE, 16),
            Err(Invalid)
        ));
        assert!(matches!(
            Civilizations::decode_modern_civic_base_for_test(&bytes, SEED + 1, SIDE, 16),
            Err(Invalid)
        ));
        let mut damaged = bytes.clone();
        damaged[4] ^= 1; // repair CRC to reach exact world binding check
        let trailer = damaged.len() - 4;
        let crc = crc32_ieee(&damaged[..trailer]);
        damaged[trailer..].copy_from_slice(&crc.to_le_bytes());
        assert!(matches!(
            Civilizations::decode_modern_civic_base_for_test(&damaged, SEED, SIDE, 16),
            Err(Invalid)
        ));
        assert!(Civilizations::decode_modern_civic_base_for_test(
            &bytes[..bytes.len() - 1],
            SEED,
            SIDE,
            16
        )
        .is_err());

        let mut cold =
            Civilizations::decode_modern_civic_base_for_test(&bytes, SEED, SIDE, 16).unwrap();
        let mut cold_ground =
            EntropyWorld::decode_ent1(&warm_ground.encode_ent1().unwrap()).unwrap();
        assert_eq!(cold.encode_modern_civic_base_for_test().unwrap(), bytes);
        assert_eq!(cold.cortex.live_agents(), hot.cortex.live_agents());
        assert_eq!(cold.state_hash(), hot.state_hash());
        let free = hot.slot_history.free.clone();
        assert!(free.len() >= 3);
        assert_eq!(
            hot.found(Culture::Dawnfolk, 107, 125, |x, y| {
                warm_ground.get_cell(i32::from(x), i32::from(y))
            }),
            Some(3)
        );
        assert_eq!(
            cold.found(Culture::Dawnfolk, 107, 125, |x, y| {
                cold_ground.get_cell(i32::from(x), i32::from(y))
            }),
            Some(3)
        );
        let newborn_slots: Vec<_> = hot
            .workers()
            .iter()
            .filter(|w| w.town == 3)
            .map(|w| (w.brain.index, w.brain.generation))
            .collect();
        assert_eq!(newborn_slots.len(), 3);
        assert!(newborn_slots
            .iter()
            .all(|(i, g)| *g >= 2 && free.contains(i)));
        assert_eq!(hot.workers(), cold.workers());
        for tick in 17..=36 {
            step(&mut hot, &mut warm_ground, tick);
            step(&mut cold, &mut cold_ground, tick);
            assert_eq!(hot.towns(), cold.towns());
            assert_eq!(hot.workers(), cold.workers());
            assert_eq!(hot.state_hash(), cold.state_hash());
            assert_eq!(
                hot.encode_modern_civic_base_for_test().unwrap(),
                cold.encode_modern_civic_base_for_test().unwrap()
            );
            assert_eq!(
                warm_ground.encode_ent1().unwrap(),
                cold_ground.encode_ent1().unwrap()
            );
        }
    }

    #[test]
    fn native_civic_and_flight_reopen_edge_harbors_on_256_without_narrowing_cells() {
        use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyWorld};
        let mut ground = EntropyWorld::new(
            256,
            256,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            64,
        )
        .unwrap();
        let dry = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 800,
            ..Default::default()
        };
        for y in 252..=255 {
            for x in 245..=255 {
                let c = if y == 255 && (250..=254).contains(&x) {
                    EntropyCell {
                        material: EntropyMaterial::Sand,
                        water_mu: 640,
                        ..dry
                    }
                } else {
                    dry
                };
                ground.set_cell(x, y, c).unwrap();
            }
        }
        let terrain = |x, y| {
            assert!(
                x < 256 && y < 256,
                "civic edge coordinates may not escape the owner"
            );
            ground.get_cell(i32::from(x), i32::from(y))
        };
        let mut hot = Civilizations::new(99, 256);
        assert_eq!(hot.found(Culture::Dawnfolk, 249, 255, terrain), Some(1));
        assert_eq!(hot.found(Culture::Emberborn, 255, 255, terrain), Some(2));
        assert_eq!(hot.found(Culture::Verdant, 256, 255, terrain), None);
        assert_eq!(hot.owner_at(255, 255), Some(2));
        assert_eq!(hot.owner_at(256, 255), None);
        hot.decree(1, 2, Decree::Alliance).unwrap();
        // Author only starting town stock in this internal codec fixture; the
        // voyage, terrain reads, native ticks, and later delivery are real.
        hot.towns[0].food = 100;
        hot.towns[0].wood = 18;
        hot.launch_supply(1, 2, terrain).unwrap();
        for t in 1..=2 {
            hot.step(t, terrain);
        }
        assert_eq!(hot.voyages()[0].position, (251, 255));
        assert!(hot.workers().iter().filter(|w| w.town == 2).any(|w| hot
            .environment_memories(w.id)
            .any(|m| (m.x, m.y, m.kind) == (254, 255, EnvironmentalIncident::Flood))));
        let civ = hot.encode_civic_checkpoint().unwrap();
        let flight = hot.encode_civic_flight_history().unwrap();
        let mut cold = Civilizations::decode_civic_checkpoint(&civ, 99, 256, 2).unwrap();
        cold.restore_civic_flight_history(&flight).unwrap();
        for tick in 3..=12 {
            for owner in [&mut hot, &mut cold] {
                owner.step(tick, terrain);
            }
            assert_eq!(
                cold.encode_civic_checkpoint().unwrap(),
                hot.encode_civic_checkpoint().unwrap()
            );
            assert_eq!(
                cold.encode_civic_flight_history().unwrap(),
                hot.encode_civic_flight_history().unwrap()
            );
            assert_eq!(cold.state_hash(), hot.state_hash());
        }
        assert_eq!(cold.civic_flight_count(), Some(12));
        assert!(cold
            .maritime_events()
            .any(|e| e.kind == MaritimeKind::Delivered));
        assert!(cold
            .maritime_events()
            .any(|e| e.kind == MaritimeKind::Returned));
        assert!(matches!(
            Civilizations::decode_civic_checkpoint(&civ, 99, 128, 2),
            Err(Invalid)
        ));
        assert!(matches!(
            Civilizations::decode_civic_checkpoint(&civ, 99, 257, 2),
            Err(Invalid)
        ));
        let mut out_of_bounds = civ;
        // First town X follows the 28-byte binding/count, u32 ID, u8 culture.
        out_of_bounds[33..35].copy_from_slice(&256u16.to_le_bytes());
        let trailer = out_of_bounds.len() - 4;
        let crc = crc32_ieee(&out_of_bounds[..trailer]);
        out_of_bounds[trailer..].copy_from_slice(&crc.to_le_bytes());
        assert!(matches!(
            Civilizations::decode_civic_checkpoint(&out_of_bounds, 99, 256, 2),
            Err(Invalid)
        ));
    }

    #[test]
    fn dense_frozen_supply_has_exact_cold_successor() {
        let mut warm = Civilizations::new(13, 32);
        assert_eq!(warm.found(Culture::Dawnfolk, 6, 10, terrain), Some(1));
        assert_eq!(warm.found(Culture::Emberborn, 12, 10, terrain), Some(2));
        warm.decree(1, 2, Decree::Alliance).unwrap();
        warm.towns[0].food = 100;
        warm.towns[0].wood = 18;
        warm.launch_supply(1, 2, terrain).unwrap();
        for tick in 1..=2 {
            warm.step(tick, terrain);
        }
        let original = warm.encode_civic_checkpoint().unwrap();
        let mut cold = Civilizations::decode_civic_checkpoint(&original, 13, 32, 2).unwrap();
        assert_eq!(cold.encode_civic_checkpoint().unwrap(), original);
        assert_eq!(warm.state_hash(), cold.state_hash());
        assert_eq!(warm.flight_record(), cold.flight_record());
        assert_eq!(cold.voyages()[0].cargo_food, SUPPLY_FOOD);
        for tick in 3..=20 {
            warm.step(tick, terrain);
            cold.step(tick, terrain);
            assert_eq!(cold.state_hash(), warm.state_hash(), "tick {tick}");
            assert_eq!(
                cold.encode_civic_checkpoint().unwrap(),
                warm.encode_civic_checkpoint().unwrap()
            );
        }
        assert!(cold
            .maritime_events()
            .any(|e| e.kind == MaritimeKind::Delivered));
        assert!(cold
            .maritime_events()
            .any(|e| e.kind == MaritimeKind::Returned));
    }

    #[test]
    fn recycled_slots_keep_real_hazard_losses_lifo_and_cold_births() {
        let mut warm = Civilizations::new(13, 32);
        assert_eq!(warm.found(Culture::Dawnfolk, 6, 10, terrain), Some(1));
        // Authored endangered residents, then real terrain damage and losses.
        for worker in &mut warm.workers[..2] {
            worker.hp = 8;
            worker.x = 5;
        }
        let flood = |x, y| {
            terrain(x, y).map(|mut c| {
                if (x, y) == (5, 10) {
                    c.water_mu = 640;
                }
                c
            })
        };
        warm.step(1, flood);
        assert_eq!(warm.slot_history.free, [0, 1]);
        assert_eq!(warm.towns()[0].residents, 1);
        assert_eq!(
            warm.events().filter(|e| e.kind == EventKind::Lost).count(),
            2
        );
        warm.towns[0].food = 80;
        let bytes = warm.encode_civic_checkpoint().unwrap();
        assert_eq!(&bytes[..4], b"CIV2");
        let mut cold = Civilizations::decode_civic_checkpoint(&bytes, 13, 32, 1).unwrap();
        assert_eq!(cold.encode_civic_checkpoint().unwrap(), bytes);
        assert_eq!(cold.state_hash(), warm.state_hash());
        for tick in 2..=16 {
            for civ in [&mut warm, &mut cold] {
                civ.step(tick, terrain);
            }
            assert_eq!(cold.state_hash(), warm.state_hash());
            assert_eq!(
                cold.encode_civic_checkpoint().unwrap(),
                warm.encode_civic_checkpoint().unwrap()
            );
        }
        assert_eq!(warm.slot_history.generations, [2, 2, 1]);
        assert!(warm.slot_history.free.is_empty());
        let recent = warm
            .workers()
            .iter()
            .skip(1)
            .map(|w| (w.id, w.brain.index, w.brain.generation))
            .collect::<Vec<_>>();
        assert_eq!(recent, [(4, 1, 2), (5, 0, 2)]);
        let bytes = warm.encode_civic_checkpoint().unwrap();
        let cold = Civilizations::decode_civic_checkpoint(&bytes, 13, 32, 16).unwrap();
        assert_eq!(cold.encode_civic_checkpoint().unwrap(), bytes);
        assert_eq!(cold.state_hash(), warm.state_hash());
    }

    #[test]
    fn checkpoint_rejects_damage_and_misbinding_but_handles_a_vacancy() {
        let mut c = Civilizations::new(41, 32);
        assert_eq!(c.found(Culture::Dawnfolk, 6, 10, terrain), Some(1));
        let valid = c.encode_civic_checkpoint().unwrap();
        for cut in 0..valid.len() {
            assert!(Civilizations::decode_civic_checkpoint(&valid[..cut], 41, 32, 0).is_err());
        }
        assert!(Civilizations::decode_civic_checkpoint(&valid, 42, 32, 0).is_err());
        assert!(Civilizations::decode_civic_checkpoint(&valid, 41, 64, 0).is_err());
        let mut corrupted = valid.clone();
        corrupted[30] = 255;
        let crc_pos = corrupted.len() - 4;
        let crc = crc32_ieee(&corrupted[..crc_pos]);
        corrupted[crc_pos..].copy_from_slice(&crc.to_le_bytes());
        assert!(Civilizations::decode_civic_checkpoint(&corrupted, 41, 32, 0).is_err());

        c.workers[0].hp = 0;
        c.remove_lost();
        c.update_leader(0);
        let encoded = c.encode_civic_checkpoint().unwrap();
        assert_eq!(&encoded[..4], b"CIV2");
        let restored = Civilizations::decode_civic_checkpoint(&encoded, 41, 32, 0).unwrap();
        assert_eq!(restored.state_hash(), c.state_hash());
    }
}
