//! Opaque staged checkpoint for the app's native era clock and recent history.
//! It restores data only; enabling it does not change the normal ABJ path.
use crate::{
    powers::{Age, PowerState},
    AgeChange,
};
use eidolith::nexus::crc32_ieee;

pub const MAX_HISTORY: usize = 32;
const ERA_INTERVAL: u64 = 96;
const HEADER: usize = 32;
const RECORD: usize = 10;
const CRC: usize = 4;
pub const MAX_BYTES: usize = HEADER + MAX_HISTORY * RECORD + CRC;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EraCheckpoint {
    tick: u64,
    power: PowerState,
    cycle_due: Option<u64>,
    history: Vec<AgeChange>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EraCheckpointError {
    Envelope,
    Checksum,
    Tick,
    Power,
    Cycle,
    History,
}

impl std::fmt::Display for EraCheckpointError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "era checkpoint: {self:?}")
    }
}
impl std::error::Error for EraCheckpointError {}

impl EraCheckpoint {
    pub fn capture(
        tick: u64,
        power: PowerState,
        cycle_due: Option<u64>,
        history: impl IntoIterator<Item = AgeChange>,
    ) -> Result<Self, EraCheckpointError> {
        let history: Vec<_> = history.into_iter().take(MAX_HISTORY + 1).collect();
        let bytes = power.encode();
        if PowerState::decode(&bytes, tick) != Some(power) {
            return Err(EraCheckpointError::Power);
        }
        if let Some(due) = cycle_due {
            if due <= tick || due - tick > ERA_INTERVAL {
                return Err(EraCheckpointError::Cycle);
            }
        }
        if history.len() > MAX_HISTORY {
            return Err(EraCheckpointError::History);
        }
        match (history.first(), history.last()) {
            (None, None) if power != PowerState::default() => {
                return Err(EraCheckpointError::History);
            }
            (Some(first), Some(last)) => {
                if (history.len() < MAX_HISTORY && first.previous != Age::Stillglass)
                    || last.next != power.age()
                    || last.tick.to_le_bytes() != bytes[1..]
                    || history
                        .iter()
                        .any(|a| a.tick > tick || a.previous == a.next)
                    || history
                        .windows(2)
                        .any(|pair| pair[0].tick > pair[1].tick || pair[0].next != pair[1].previous)
                {
                    return Err(EraCheckpointError::History);
                }
            }
            _ => {}
        }
        Ok(Self {
            tick,
            power,
            cycle_due,
            history,
        })
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }
    pub fn power(&self) -> PowerState {
        self.power
    }
    pub fn cycle_due(&self) -> Option<u64> {
        self.cycle_due
    }
    pub fn history(&self) -> &[AgeChange] {
        &self.history
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(HEADER + RECORD * self.history.len() + CRC);
        out.extend_from_slice(b"AER1");
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&self.power.encode());
        out.push(self.history.len() as u8);
        out.extend_from_slice(&[0; 2]);
        out.extend_from_slice(&self.cycle_due.unwrap_or(0).to_le_bytes());
        for a in &self.history {
            out.extend_from_slice(&a.tick.to_le_bytes());
            out.push(a.previous as u8);
            out.push(a.next as u8);
        }
        out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
        out
    }

    /// Check the frame's clock against the surrounding authority. Individual
    /// era ordinals and phase alignment are verified before any caller installs it.
    pub fn decode(bytes: &[u8], expected_tick: u64) -> Result<Self, EraCheckpointError> {
        if !(HEADER + CRC..=MAX_BYTES).contains(&bytes.len())
            || &bytes[..4] != b"AER1"
            || bytes[22..24] != [0; 2]
        {
            return Err(EraCheckpointError::Envelope);
        }
        let count = usize::from(bytes[21]);
        let end = bytes.len() - CRC;
        if count > MAX_HISTORY || end != HEADER + count * RECORD {
            return Err(EraCheckpointError::Envelope);
        }
        if crc32_ieee(&bytes[..end]).to_le_bytes() != bytes[end..] {
            return Err(EraCheckpointError::Checksum);
        }
        let tick = u64::from_le_bytes(bytes[4..12].try_into().unwrap());
        if tick != expected_tick {
            return Err(EraCheckpointError::Tick);
        }
        let power = PowerState::decode(&bytes[12..21], tick).ok_or(EraCheckpointError::Power)?;
        let due = u64::from_le_bytes(bytes[24..32].try_into().unwrap());
        let mut history = Vec::with_capacity(count);
        for row in bytes[HEADER..end].chunks_exact(RECORD) {
            history.push(AgeChange {
                tick: u64::from_le_bytes(row[..8].try_into().unwrap()),
                previous: Age::from_wire(row[8]).ok_or(EraCheckpointError::History)?,
                next: Age::from_wire(row[9]).ok_or(EraCheckpointError::History)?,
            });
        }
        Self::capture(tick, power, (due != 0).then_some(due), history)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Preset, World};
    fn repair(bytes: &mut [u8]) {
        let end = bytes.len() - CRC;
        let sum = crc32_ieee(&bytes[..end]).to_le_bytes();
        bytes[end..].copy_from_slice(&sum);
    }

    #[test]
    fn real_same_tick_changes_keep_exact_order_and_current_clock() {
        let mut world = World::new(83, Preset::Ring, 16).unwrap();
        let mut typed = PowerState::default();
        assert_eq!(
            EraCheckpoint::capture(0, typed, None, [])
                .unwrap()
                .encode()
                .len(),
            HEADER + CRC
        );
        world.set_age_cycle(true).unwrap();
        for age in [Age::Veilrain, Age::Frostveil, Age::Masonlight] {
            assert!(typed.set_age(&world, 0, age).unwrap());
            assert!(world.set_age(0, age).unwrap());
        }
        world.advance().unwrap();
        assert!(typed.set_age(&world, 1, Age::Hushfall).unwrap());
        assert!(world.set_age(1, Age::Hushfall).unwrap());
        let snapshot = EraCheckpoint::capture(
            world.tick(),
            typed,
            world.age_cycle(),
            world.age_changes().copied(),
        )
        .unwrap();
        assert_eq!(snapshot.cycle_due(), Some(97));
        assert_eq!(snapshot.power().age(), world.age());
        let bytes = snapshot.encode();
        let cold = EraCheckpoint::decode(&bytes, 1).unwrap();
        assert_eq!(cold, snapshot);
        assert_eq!(cold.encode(), bytes);
        assert_eq!(
            cold.history().iter().map(|r| r.tick).collect::<Vec<_>>(),
            [0, 0, 0, 1]
        );
        assert_eq!(
            cold.history().iter().map(|r| r.next).collect::<Vec<_>>(),
            [
                Age::Veilrain,
                Age::Frostveil,
                Age::Masonlight,
                Age::Hushfall
            ]
        );
        assert_eq!(
            EraCheckpoint::decode(&bytes, 0),
            Err(EraCheckpointError::Tick)
        );
    }

    #[test]
    fn trimmed_live_history_is_bounded_and_bad_or_impossible_frames_reject() {
        let mut world = World::new(83, Preset::Ring, 16).unwrap();
        let mut typed = PowerState::default();
        for turn in 0..41 {
            let age = if turn % 2 == 0 {
                Age::Seedtide
            } else {
                Age::Thawreach
            };
            assert!(typed.set_age(&world, 0, age).unwrap());
            assert!(world.set_age(0, age).unwrap());
        }
        let make = |due| EraCheckpoint::capture(0, typed, due, world.age_changes().copied());
        assert_eq!(make(Some(0)), Err(EraCheckpointError::Cycle));
        assert_eq!(make(Some(97)), Err(EraCheckpointError::Cycle));
        assert_eq!(
            EraCheckpoint::capture(0, typed, None, []),
            Err(EraCheckpointError::History)
        );
        let checkpoint = make(Some(96)).unwrap();
        let raw = checkpoint.encode();
        assert_eq!(raw.len(), MAX_BYTES);
        assert_eq!(EraCheckpoint::decode(&raw, 0).unwrap(), checkpoint);
        let mut corrupt = raw.clone();
        corrupt[HEADER + 9] = 250;
        assert_eq!(
            EraCheckpoint::decode(&corrupt, 0),
            Err(EraCheckpointError::Checksum)
        );
        repair(&mut corrupt);
        assert_eq!(
            EraCheckpoint::decode(&corrupt, 0),
            Err(EraCheckpointError::History)
        );
        let mut impossible = raw.clone();
        impossible[HEADER] = 1;
        repair(&mut impossible);
        assert_eq!(
            EraCheckpoint::decode(&impossible, 0),
            Err(EraCheckpointError::History)
        );
        let mut impossible = raw.clone();
        impossible[13] = 1; // future PowerState::changed_at
        repair(&mut impossible);
        assert_eq!(
            EraCheckpoint::decode(&impossible, 0),
            Err(EraCheckpointError::Power)
        );
        let mut impossible = raw.clone();
        impossible[HEADER + RECORD + 8] = Age::Masonlight as u8; // breaks two successive transitions
        repair(&mut impossible);
        assert_eq!(
            EraCheckpoint::decode(&impossible, 0),
            Err(EraCheckpointError::History)
        );
        assert_eq!(
            EraCheckpoint::decode(&raw[..raw.len() - 1], 0),
            Err(EraCheckpointError::Envelope)
        );
    }
}
