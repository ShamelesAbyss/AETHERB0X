//! A private rolling session has one immutable AFP1 owner plus a small
//! command suffix. Ownership is explicit. Neither piece is an ABJ backup.
//! Only the app-private provider can authenticate the exact pair in its slot.
use super::*;
use crate::frontier_checkpoint as checkpoint;
use std::sync::Arc;

pub const MAX_BASE_BYTES: usize = checkpoint::MAX;
pub const MAX_TAIL_BYTES: usize = 65_536 - 8;
pub const MAX_BYTES: usize = 8 + MAX_BASE_BYTES + MAX_TAIL_BYTES;
pub const MAX_TAIL_TICKS: u64 = 32;
pub const MAX_TAIL_COMMANDS: usize = 256;
pub(super) const LAST_TICK: u64 = i64::MAX as u64;
const BINDING_LEN: usize = 32;
const TRAILER: usize = 20;
const MIN_TAIL: usize = HEADER + TRAILER + CHECKSUM;

pub(super) struct Anchor {
    bytes: Arc<[u8]>,
    generation: u64,
    at: u64,
}

impl std::fmt::Debug for Anchor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Anchor")
            .field("generation", &self.generation)
            .field("tick", &self.at)
            .field("bytes", &self.bytes.len())
            .finish()
    }
}

fn valid_sizes(base: &[u8], tail: &[u8]) -> bool {
    (8 + BINDING_LEN + CHECKSUM..=MAX_BASE_BYTES).contains(&base.len())
        && (MIN_TAIL..=MAX_TAIL_BYTES).contains(&tail.len())
}

impl Journal {
    pub fn is_rolling(&self) -> bool {
        self.anchor.is_some()
    }

    fn private_header(&self, tag: &[u8; 4], tick: u64) -> Vec<u8> {
        let mut header = Vec::with_capacity(BINDING_LEN);
        header.extend_from_slice(tag);
        header.extend_from_slice(&self.seed.to_le_bytes());
        header.extend_from_slice(&self.side.to_le_bytes());
        header.push(encode_enum(&PRESETS, self.preset));
        header.push(self.header_rules());
        header.extend_from_slice(&tick.to_le_bytes());
        header
    }

    fn identity(&self, at: u64, generation: u64) -> Vec<u8> {
        let mut id = self.private_header(b"AFB1", at);
        id.extend_from_slice(&generation.to_le_bytes());
        id
    }

    fn base_info(&self, at: u64) -> JournalDescriptor {
        JournalDescriptor {
            seed: self.seed,
            side: self.side,
            preset: self.preset,
            terminal_tick: at,
            actions: 0,
        }
    }

    fn stage_anchor(&self, w: &World) -> Result<Anchor, JournalError> {
        if !self.frontier || self.tick > LAST_TICK {
            return Err(JournalError::WorldMismatch);
        }
        let generation = self
            .anchor
            .as_ref()
            .map_or(0, |b| b.generation)
            .checked_add(1)
            .ok_or(JournalError::Limit)?;
        let binding = self.identity(self.tick, generation);
        let bytes = checkpoint::freeze_bound(w, &binding, self.base_info(self.tick))
            .ok_or(JournalError::Envelope)?;
        Ok(Anchor {
            bytes: bytes.into(),
            generation,
            at: self.tick,
        })
    }

    fn install_anchor(&mut self, next: Anchor) {
        self.anchor = Some(next);
        // Discard capacity too. A full 8192-command import history must not
        // remain resident for the lifetime of a 256-command tail.
        self.entries = Vec::new();
        self.imports = 0;
    }

    /// Opt in or compact explicitly on the simulation owner. Enrollment is
    /// irreversible for this candidate. Keep the active portable owner and
    /// its slot until an authenticated private save is durably published.
    pub fn roll_frontier(&mut self, world: &World) -> Result<(), JournalError> {
        *self = self.new_rolling_copy(world)?;
        Ok(())
    }

    /// Stage enrollment without changing the source. Install only if the
    /// durable publication succeeded and this exact World is still current.
    pub fn new_rolling_copy(&self, world: &World) -> Result<Self, JournalError> {
        self.same_session(world)?;
        let next = self.stage_anchor(world)?;
        let mut copy = Self::create(
            self.seed, self.preset, self.side, self.ruleset, true, self.independent,
        )?;
        copy.peaceful = self.peaceful;
        copy.tick = self.tick;
        copy.install_anchor(next);
        Ok(copy)
    }

    pub(super) fn commit_rolling(
        &mut self,
        w: &mut World,
        command: Command,
    ) -> Result<Receipt, JournalError> {
        check_command(command, self.side)?;
        let imported = usize::from(matches!(command, Command::Import { .. }));
        let must_roll = self.entries.len() >= MAX_TAIL_COMMANDS
            || encoded_len(self.entries.len() + 1, self.imports + imported) + TRAILER
                > MAX_TAIL_BYTES;
        let mut candidate = if must_roll {
            let next = self.stage_anchor(w)?;
            let mut first = Vec::new();
            first
                .try_reserve_exact(1)
                .map_err(|_| JournalError::Limit)?;
            Some((next, first))
        } else {
            self.entries
                .try_reserve(1)
                .map_err(|_| JournalError::Limit)?;
            None
        };
        let entry = Entry {
            tick: self.tick,
            command,
        };
        // Failed commands never cause compaction, even at the exact limit.
        let receipt = apply(w, entry)?;
        if let Some((anchor, mut first)) = candidate.take() {
            first.push(entry);
            self.install_anchor(anchor);
            self.entries = first;
        } else {
            self.entries.push(entry);
        }
        self.imports += imported;
        Ok(receipt)
    }

    pub(super) fn advance_rolling(&mut self, w: &mut World) -> Result<(), JournalError> {
        if self.tick >= LAST_TICK {
            return Err(JournalError::Limit);
        }
        let at = self.anchor.as_ref().ok_or(JournalError::Envelope)?.at;
        let next = if self
            .tick
            .checked_sub(at)
            .ok_or(JournalError::WorldMismatch)?
            >= MAX_TAIL_TICKS
        {
            Some(self.stage_anchor(w)?)
        } else {
            None
        };
        w.advance()?;
        if let Some(next) = next {
            self.install_anchor(next);
        }
        self.tick += 1;
        Ok(())
    }

    /// A zero-copy base reference and an independently allocated suffix.
    /// Authenticate both immutable byte strings together, with the slot and
    /// publication identity. A generation or a checksum grants no authority.
    pub fn rolling_parts(&self) -> Option<(Arc<[u8]>, Vec<u8>)> {
        let a = self.anchor.as_ref()?;
        let elapsed = self.tick.checked_sub(a.at)?;
        if elapsed > MAX_TAIL_TICKS || self.entries.len() > MAX_TAIL_COMMANDS {
            return None;
        }
        let mut tail = self.private_header(b"AFT1", elapsed);
        tail.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        for entry in &self.entries {
            let relative = Entry {
                tick: entry.tick.checked_sub(a.at)?,
                command: entry.command,
            };
            tail.extend_from_slice(&encode_entry(relative));
            if let Command::Import { card, .. } = &entry.command {
                tail.extend_from_slice(card);
            }
        }
        tail.extend_from_slice(&a.generation.to_le_bytes());
        tail.extend_from_slice(&a.at.to_le_bytes());
        tail.extend_from_slice(&a.bytes[a.bytes.len() - 4..]);
        tail.extend_from_slice(&crc32_ieee(&tail).to_le_bytes());
        valid_sizes(&a.bytes, &tail).then(|| (a.bytes.clone(), tail))
    }

    /// Flat AFR1 for hosts that atomically publish a single bounded frame.
    pub fn encode_rolling(&self) -> Option<Vec<u8>> {
        let (base, tail) = self.rolling_parts()?;
        let mut out = Vec::with_capacity(8 + base.len() + tail.len());
        out.extend_from_slice(b"AFR1");
        out.extend_from_slice(&(base.len() as u32).to_le_bytes());
        out.extend_from_slice(&base);
        out.extend_from_slice(&tail);
        Some(out)
    }

    /// For app-private storage only. The host must authenticate the entire
    /// exact frame in its original slot. Never route file-picker input here.
    pub fn reopen_rolling(
        bytes: &[u8],
        authenticate: impl FnOnce(&[u8]) -> bool,
    ) -> Result<(Self, World), JournalError> {
        if !(8..=MAX_BYTES).contains(&bytes.len())
            || !authenticate(bytes)
            || !bytes.starts_with(b"AFR1")
        {
            return Err(JournalError::Envelope);
        }
        let n = u32_at(bytes, 4) as usize;
        if n > MAX_BASE_BYTES || n > bytes.len() - 8 {
            return Err(JournalError::Envelope);
        }
        let (base, tail) = bytes[8..].split_at(n);
        Self::resume_verified(base, tail)
    }

    pub fn reopen_rolling_parts(
        base: &[u8],
        tail: &[u8],
        authenticate: impl FnOnce(&[u8], &[u8]) -> bool,
    ) -> Result<(Self, World), JournalError> {
        if !valid_sizes(base, tail) || !authenticate(base, tail) {
            return Err(JournalError::Envelope);
        }
        Self::resume_verified(base, tail)
    }

    fn resume_verified(base: &[u8], tail: &[u8]) -> Result<(Self, World), JournalError> {
        if !valid_sizes(base, tail)
            || !base.starts_with(b"AFP1")
            || !tail.starts_with(b"AFT1")
            || u32_at(base, 4) as usize != BINDING_LEN
        {
            return Err(JournalError::Envelope);
        }
        let end = tail.len() - 4;
        if crc32_ieee(&tail[..end]) != u32_at(tail, end) {
            return Err(JournalError::Checksum);
        }
        let trailer = end - TRAILER;
        let generation = u64_at(tail, trailer);
        let at = u64_at(tail, trailer + 8);
        let elapsed = u64_at(tail, 16);
        let terminal = at.checked_add(elapsed).ok_or(JournalError::Limit)?;
        if generation == 0
            || terminal > LAST_TICK
            || elapsed > MAX_TAIL_TICKS
            || u32_at(tail, 24) as usize > MAX_TAIL_COMMANDS
            || tail[trailer + 16..end] != base[base.len() - 4..]
        {
            return Err(JournalError::Envelope);
        }

        // Only relative commands pass through the existing bounded ABJF
        // structural decoder. Never pass this fragment to Journal::reopen.
        let mut relative = tail[..trailer].to_vec();
        relative[..4].copy_from_slice(b"ABJF");
        relative.extend_from_slice(&crc32_ieee(&relative).to_le_bytes());
        let mut j = Self::decode(&relative)?;
        let id = j.identity(at, generation);
        if base[8..8 + BINDING_LEN] != id {
            return Err(JournalError::WorldMismatch);
        }
        let mut w =
            checkpoint::thaw_bound(&id, base, j.base_info(at)).ok_or(JournalError::Envelope)?;
        j.tick = at;
        j.same_session(&w)?;
        // Same-tick commands after the checkpoint belong to the tail,
        // including commands at the final tick with no subsequent step.
        for e in &mut j.entries {
            e.tick = at.checked_add(e.tick).ok_or(JournalError::Limit)?;
            while w.tick() < e.tick {
                w.advance()?;
            }
            apply(&mut w, *e)?;
        }
        while w.tick() < terminal {
            w.advance()?;
        }
        w.take_sound_events();
        j.tick = terminal;
        j.same_session(&w)?;
        j.anchor = Some(Anchor {
            bytes: base.into(),
            generation,
            at,
        });
        Ok((j, w))
    }
}
