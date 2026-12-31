//! Restore only the opt-in world's single-owner NEXUS cursor via stock APIs.
//! NEXUS publishes the last consumed digest. The current owners can have
//! same-tick edits newer than that digest; never substitute a current hash.
use eidolith::nexus::{
    CapabilityFlags, NexusEngine, NexusError, NexusLifecycleState, NexusSettingsV1, CAP_ENTROPY,
};

const MAGIC: &[u8; 4] = b"AXC1";
pub const CURSOR_BYTES: usize = 38;
pub const MAX_CURSOR_TICK: u64 = 1_048_576;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NexusCursor {
    seed: u64,
    side: u16,
    tick: u64,
    last_consumed_digest: u64,
    native_hash: u64,
}

#[derive(Debug)]
pub enum CursorError {
    Binding,
    Shape,
    Limit,
    UnsupportedLifecycle,
    Mismatch,
    Engine(NexusError),
}

impl From<NexusError> for CursorError {
    fn from(value: NexusError) -> Self {
        Self::Engine(value)
    }
}

pub(crate) fn profile(seed: u64, side: u16) -> NexusSettingsV1 {
    let mut settings = NexusSettingsV1::minimal_headless(seed);
    settings.world_width = i32::from(side);
    settings.world_height = i32::from(side);
    settings.requested_capabilities = settings
        .requested_capabilities
        .union(CapabilityFlags(CAP_ENTROPY));
    settings
}

impl NexusCursor {
    pub(crate) fn capture(
        owner: &NexusEngine,
        seed: u64,
        side: u16,
        tick: u64,
        digest: Option<u64>,
    ) -> Result<Self, CursorError> {
        if owner.settings() != profile(seed, side) || owner.tick() != tick {
            return Err(CursorError::Binding);
        }
        let snap = owner.capture_snapshot();
        if snap.lifecycle != NexusLifecycleState::Running
            || snap.cancelled_ops != 0
            || snap.snapshot_epoch != tick.saturating_add(1)
            || snap.tracked_bytes != std::mem::size_of::<NexusEngine>() as u64
        {
            return Err(CursorError::UnsupportedLifecycle);
        }
        if digest.is_some() != (tick > 0) {
            return Err(CursorError::Shape);
        }
        let state = Self {
            seed,
            side,
            tick,
            last_consumed_digest: digest.unwrap_or(0),
            native_hash: snap.state_hash,
        };
        state.validate()?;
        Ok(state)
    }

    fn validate(self) -> Result<(), CursorError> {
        if !(16..=256).contains(&self.side) || (self.tick == 0 && self.last_consumed_digest != 0) {
            return Err(CursorError::Shape);
        }
        if self.tick > MAX_CURSOR_TICK {
            return Err(CursorError::Limit);
        }
        Ok(())
    }

    pub(crate) fn consumed_digest(self) -> Option<u64> {
        (self.tick > 0).then_some(self.last_consumed_digest)
    }

    pub fn encode(self) -> [u8; CURSOR_BYTES] {
        let mut out = [0; CURSOR_BYTES];
        out[0..4].copy_from_slice(MAGIC);
        out[4..12].copy_from_slice(&self.seed.to_le_bytes());
        out[12..14].copy_from_slice(&self.side.to_le_bytes());
        out[14..22].copy_from_slice(&self.tick.to_le_bytes());
        out[22..30].copy_from_slice(&self.last_consumed_digest.to_le_bytes());
        out[30..38].copy_from_slice(&self.native_hash.to_le_bytes());
        out
    }

    /// The enclosing checkpoint owns integrity validation of these bytes.
    /// The caller supplies independently validated realm identity.
    pub fn decode(bytes: &[u8], seed: u64, side: u16, tick: u64) -> Result<Self, CursorError> {
        if bytes.len() != CURSOR_BYTES || &bytes[0..4] != MAGIC {
            return Err(CursorError::Shape);
        }
        let word = |i| u64::from_le_bytes(bytes[i..i + 8].try_into().expect("fixed cursor width"));
        let state = Self {
            seed: word(4),
            side: u16::from_le_bytes([bytes[12], bytes[13]]),
            tick: word(14),
            last_consumed_digest: word(22),
            native_hash: word(30),
        };
        if (state.seed, state.side, state.tick) != (seed, side, tick) {
            return Err(CursorError::Binding);
        }
        state.validate()?;
        Ok(state)
    }

    /// Starts a fresh owner on this thread. Intermediate digest values in the
    /// private catch-up are never published; native NEXUS resets its hash on each
    /// advance, so only the final known digest is needed. No simulation runs.
    pub fn reopen(self) -> Result<NexusEngine, CursorError> {
        self.validate()?;
        let mut owner = NexusEngine::initialize(profile(self.seed, self.side))?;
        owner.start()?;
        for _ in 1..self.tick {
            owner.advance_tick(0)?;
        }
        if self.tick > 0 {
            owner.advance_tick(self.last_consumed_digest)?;
        }
        if owner.state_hash() != self.native_hash {
            return Err(CursorError::Mismatch);
        }
        Ok(owner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Input, Preset, Tool, World};

    #[test]
    fn world_tick_cursor_survives_same_tick_edits_and_has_exact_native_continuation() {
        let mut world = World::new(42, Preset::BoxWorld, 24).unwrap();
        assert_eq!(
            world
                .staged_nexus_cursor()
                .unwrap()
                .reopen()
                .unwrap()
                .capture_snapshot(),
            world.nexus.capture_snapshot()
        );
        for _ in 0..29 {
            world.advance().unwrap();
        }
        world
            .apply(Input {
                tick: 29,
                x: 8,
                y: 8,
                tool: Tool::Rain,
            })
            .unwrap();
        let bytes = world.staged_nexus_cursor().unwrap().encode();
        let mut reopened = NexusCursor::decode(&bytes, 42, 24, 29)
            .unwrap()
            .reopen()
            .unwrap();
        assert_eq!(reopened.capture_snapshot(), world.nexus.capture_snapshot());
        world.advance().unwrap();
        assert_eq!(
            reopened
                .advance_tick(world.last_nexus_digest.unwrap())
                .unwrap(),
            world.nexus.capture_snapshot()
        );
        assert!(matches!(
            NexusCursor::decode(&bytes, 43, 24, 29),
            Err(CursorError::Binding)
        ));
        let mut digest = bytes;
        digest[22] ^= 1;
        assert!(matches!(
            NexusCursor::decode(&digest, 42, 24, 29).unwrap().reopen(),
            Err(CursorError::Mismatch)
        ));
        let mut tick = bytes;
        tick[14..22].copy_from_slice(&(MAX_CURSOR_TICK + 1).to_le_bytes());
        assert!(matches!(
            NexusCursor::decode(&tick, 42, 24, MAX_CURSOR_TICK + 1),
            Err(CursorError::Limit)
        ));
    }
}
