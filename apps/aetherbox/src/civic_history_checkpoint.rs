//! Experimental history section for real SYNAPSE flight observations only.
//! CIV1/CIV2 already preserve civic, leadership, accord and voyage receipts.
//! The stock recorder exposes only its latest row: an app mirror must observe
//! the same real rows at record time. Historical native counters are not
//! fabricated by replaying dummy records after loading.
use super::{Civilizations, FlightRecord, FlightRecorder, MAX_WORKERS};
use eidolith::nexus::crc32_ieee;
use std::{collections::VecDeque, fmt};

use crate::civilizations::freezer::fields;
fields!(FlightHistory {history, total, complete});

impl FlightHistory {
    /// Preserve the native ring even when the legacy CFH1 size check
    /// marked the mirror ineligible for its older export format.
    pub(super) fn restore_ring(&self, tick: u64, max_entities: usize) -> Option<FlightRecorder> {
        let mut prior = 0;
        for row in &self.history {
            if row.tick <= prior || row.tick > tick || row.entities as usize > max_entities
                || row.sim_us != 0 {
                return None;
            }
            prior = row.tick;
        }
        if self.total > tick { return None; }
        let tail = self.history.iter().copied().collect::<Vec<_>>();
        FlightRecorder::from_tail(CAP, self.total, &tail)
    }
}

const CAP: usize = 128;
const HEADER: usize = 32;
const RECORD: usize = 24;
const CRC: usize = 4;
pub const MAX_CIVIC_HISTORY_BYTES: usize = HEADER + CAP * RECORD + CRC;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CivicHistoryError {
    Format,
    Binding,
    Clock,
    Observation,
    MismatchedLatest,
    Incomplete,
}
impl fmt::Display for CivicHistoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "civic history: {self:?}")
    }
}
impl std::error::Error for CivicHistoryError {}

pub(super) struct FlightHistory {
    history: VecDeque<FlightRecord>,
    total: u64,
    complete: bool,
}

impl Default for FlightHistory {
    fn default() -> Self {
        Self {
            history: VecDeque::new(),
            total: 0,
            complete: true,
        }
    }
}

impl FlightHistory {
    /// CIV1/CIV2 load restores an isolated latest observation, not history.
    pub(super) fn from_latest(latest: Option<FlightRecord>) -> Self {
        match latest {
            None => Self::default(),
            Some(record) => Self {
                history: VecDeque::from([record]),
                total: 1,
                complete: false,
            },
        }
    }

    /// Observe the very same native row passed into FlightRecorder.
    pub(super) fn push(&mut self, record: FlightRecord) {
        if self.history.back().is_some_and(|r| r.tick >= record.tick) || !valid_observation(record)
        {
            self.complete = false;
        }
        if self.history.len() == CAP {
            self.history.pop_front();
        }
        self.history.push_back(record);
        self.total = self.total.saturating_add(1);
    }
    pub(super) fn rows(&self) -> impl DoubleEndedIterator<Item = &FlightRecord> {
        self.history.iter()
    }
    pub(super) fn total(&self) -> Option<u64> {
        self.complete.then_some(self.total)
    }

    pub(super) fn encode(
        &self,
        seed: u64,
        side: u16,
        tick: u64,
    ) -> Result<Vec<u8>, CivicHistoryError> {
        if !self.complete {
            return Err(CivicHistoryError::Incomplete);
        }
        if self.history.back().is_some_and(|r| r.tick > tick) || self.total > tick {
            return Err(CivicHistoryError::Clock);
        }
        let mut b = Vec::with_capacity(HEADER + self.history.len() * RECORD + CRC);
        b.extend(b"CFH1");
        b.extend(seed.to_le_bytes());
        b.extend(side.to_le_bytes());
        b.extend(tick.to_le_bytes());
        b.extend(self.total.to_le_bytes());
        b.extend((self.history.len() as u16).to_le_bytes());
        for r in &self.history {
            b.extend(r.tick.to_le_bytes());
            b.extend(r.state_hash.to_le_bytes());
            b.extend(r.entities.to_le_bytes());
            b.extend(r.sim_us.to_le_bytes());
        }
        b.extend(crc32_ieee(&b).to_le_bytes());
        Ok(b)
    }
    fn decode(bytes: &[u8], seed: u64, side: u16, tick: u64) -> Result<Self, CivicHistoryError> {
        if !(HEADER + CRC..=MAX_CIVIC_HISTORY_BYTES).contains(&bytes.len()) {
            return Err(CivicHistoryError::Format);
        }
        let (body, crc) = bytes.split_at(bytes.len() - CRC);
        if &body[..4] != b"CFH1" || crc32_ieee(body).to_le_bytes() != crc {
            return Err(CivicHistoryError::Format);
        }
        if body[4..12] != seed.to_le_bytes()
            || body[12..14] != side.to_le_bytes()
            || body[14..22] != tick.to_le_bytes()
        {
            return Err(CivicHistoryError::Binding);
        }
        let total = read64(&body[22..30]);
        let n = usize::from(u16::from_le_bytes([body[30], body[31]]));
        if n > CAP || n as u64 != total.min(CAP as u64) || body.len() != HEADER + n * RECORD {
            return Err(CivicHistoryError::Format);
        }
        if total > tick {
            return Err(CivicHistoryError::Clock);
        }
        let mut history = VecDeque::<FlightRecord>::with_capacity(n);
        for row in body[HEADER..].chunks_exact(RECORD) {
            let r = FlightRecord {
                tick: read64(&row[..8]),
                state_hash: read64(&row[8..16]),
                entities: read32(&row[16..20]),
                sim_us: read32(&row[20..24]),
            };
            if r.tick > tick || history.back().is_some_and(|p| p.tick >= r.tick) {
                return Err(CivicHistoryError::Clock);
            }
            if !valid_observation(r) {
                return Err(CivicHistoryError::Observation);
            }
            history.push_back(r);
        }
        if history.back().is_some_and(|r| r.tick < total)
            || history.front().is_some_and(|r| r.tick <= total - n as u64)
        {
            return Err(CivicHistoryError::Clock);
        }
        Ok(Self {
            history,
            total,
            complete: true,
        })
    }
}

fn valid_observation(r: FlightRecord) -> bool {
    // The current app publishes population and actual deterministic state,
    // no measured duration. Do not synthesize timings during decode.
    r.tick > 0 && r.entities as usize <= MAX_WORKERS && r.sim_us == 0
}
fn read64(b: &[u8]) -> u64 {
    u64::from_le_bytes(b.try_into().expect("validated field slice"))
}
fn read32(b: &[u8]) -> u32 {
    u32::from_le_bytes(b.try_into().expect("validated field slice"))
}

impl Civilizations {
    pub fn encode_civic_flight_history(&self) -> Result<Vec<u8>, CivicHistoryError> {
        if self.flight_history.rows().next_back().copied() != self.flight.latest() {
            return Err(CivicHistoryError::Incomplete);
        }
        self.flight_history.encode(self.seed, self.side, self.tick)
    }

    /// Validate against an existing staged civic owner and only then install
    /// the exact observed tail. Never replace the owner's gameplay state.
    pub fn restore_civic_flight_history(&mut self, bytes: &[u8]) -> Result<(), CivicHistoryError> {
        let history = FlightHistory::decode(bytes, self.seed, self.side, self.tick)?;
        if history.rows().next_back().copied() != self.flight.latest() {
            return Err(CivicHistoryError::MismatchedLatest);
        }
        let mut stock = FlightRecorder::new(CAP);
        for &row in history.rows() {
            stock.record(row);
        }
        self.flight = stock;
        self.flight_history = history;
        Ok(())
    }

    /// The observed tail; may be partial after a legacy civic-only restore.
    /// See civic_flight_count() for completeness.
    pub fn civic_flight_history(&self) -> impl DoubleEndedIterator<Item = FlightRecord> + '_ {
        let legacy_latest = self
            .flight
            .latest()
            .filter(|&r| self.flight_history.rows().next_back().copied() != Some(r));
        self.flight_history.rows().copied().chain(legacy_latest)
    }
    /// App-observed count, never the inaccessible native historical counter.
    pub fn civic_flight_count(&self) -> Option<u64> {
        (self.flight_history.rows().next_back().copied() == self.flight.latest())
            .then(|| self.flight_history.total())
            .flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::civilizations::Culture;
    use eidolith::entropy::{EntropyCell, EntropyMaterial};

    fn soil(_: u16, _: u16) -> Option<EntropyCell> {
        Some(EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 500,
            ..Default::default()
        })
    }
    fn recompute_crc(dst: &mut [u8]) {
        let end = dst.len() - CRC;
        let checksum = crc32_ieee(&dst[..end]).to_le_bytes();
        dst[end..].copy_from_slice(&checksum);
    }
    #[test]
    fn real_native_tick_history_survives_overflow_cold_load_and_next_append() {
        let mut hot = Civilizations::new(17, 32);
        assert_eq!(hot.found(Culture::Dawnfolk, 15, 16, soil), Some(1));
        for t in 1..=150 {
            hot.step(t, soil);
        }
        assert!(hot
            .events()
            .any(|e| e.kind == crate::civilizations::EventKind::Founded));
        assert_eq!(hot.civic_flight_count(), Some(150));
        let mut cold = Civilizations::decode_civic_checkpoint(
            &hot.encode_civic_checkpoint().unwrap(),
            17,
            32,
            150,
        )
        .unwrap();
        assert_eq!(cold.civic_flight_count(), None);
        assert_eq!(cold.civic_flight_history().count(), 1);
        assert_eq!(
            cold.encode_civic_flight_history(),
            Err(CivicHistoryError::Incomplete)
        );
        let history = hot.encode_civic_flight_history().unwrap();
        cold.restore_civic_flight_history(&history).unwrap();
        assert_eq!(cold.encode_civic_flight_history().unwrap(), history);
        assert_eq!(cold.state_hash(), hot.state_hash());
        assert_eq!(cold.civic_flight_history().count(), CAP);
        assert_eq!(cold.civic_flight_history().next().unwrap().tick, 23);
        assert_eq!(cold.civic_flight_count(), Some(150));
        assert_eq!(cold.flight_record(), hot.flight_record());
        for civ in [&mut hot, &mut cold] {
            civ.step(151, soil);
        }
        assert_eq!(cold.civic_flight_history().next().unwrap().tick, 24);
        assert_eq!(cold.civic_flight_count(), Some(151));
        assert_eq!(
            cold.encode_civic_flight_history().unwrap(),
            hot.encode_civic_flight_history().unwrap()
        );
        assert_eq!(cold.state_hash(), hot.state_hash());
    }
    #[test]
    fn damaged_or_unbound_flight_history_cannot_modify_staged_owner() {
        let mut c = Civilizations::new(11, 32);
        c.step(1, soil);
        let before = c.encode_civic_flight_history().unwrap();
        for cut in 0..before.len() {
            assert!(c.restore_civic_flight_history(&before[..cut]).is_err());
        }
        let mut wrong = before.clone();
        wrong[HEADER + 8] ^= 8;
        recompute_crc(&mut wrong);
        assert_eq!(
            c.restore_civic_flight_history(&wrong),
            Err(CivicHistoryError::MismatchedLatest)
        );
        let mut wrong = before.clone();
        wrong[HEADER + 20] = 1;
        recompute_crc(&mut wrong);
        assert_eq!(
            c.restore_civic_flight_history(&wrong),
            Err(CivicHistoryError::Observation)
        );
        let mut wrong = before.clone();
        wrong[4] ^= 1;
        recompute_crc(&mut wrong);
        assert_eq!(
            c.restore_civic_flight_history(&wrong),
            Err(CivicHistoryError::Binding)
        );
        assert_eq!(c.encode_civic_flight_history().unwrap(), before);

        let mut stripped = Civilizations::decode_civic_checkpoint(
            &c.encode_civic_checkpoint().unwrap(),
            11,
            32,
            1,
        )
        .unwrap();
        stripped.step(2, soil);
        assert_eq!(stripped.civic_flight_count(), None);
        assert_eq!(stripped.civic_flight_history().count(), 2);
        assert_eq!(
            stripped.encode_civic_flight_history(),
            Err(CivicHistoryError::Incomplete)
        );
    }
}
