//! Portable, versioned, bounded checkpoint + journal continuation (`ABD1`).
//!
//! # Staged Checkpoint Owner Audit (verified against signed v0.2.0 `b07e9dc8`)
//!
//! Serialized and restored on both `V010` (`CIV1`/`CIV2` + `CAL1`) and `V020`
//! (`CIV3` + `CAL2` + `SectionTag::Ruleset`):
//! - `GroundCivicAge` (`ground_checkpoint` + `CIV1`/`CIV2`/`CIV3`): terrain
//!   cells, Chronos clock, World age, towns, workers, CORTEX brains, MNEMOSYNE
//!   memory, accords, grievances, voyages (including `Siege`), maritime events
//!   (including `FortBreached`/`Lost`), `fort_hp`, `construction`,
//!   `dispute_causes`, and `decisions`.
//! - `BiomeSubstrate`, `AtlasOverrides`, `Bestiary` (`ABG1`–`ABG4`),
//!   `Population`, `PopulationReport`, `Exotics` (`AXF1`), `Field`,
//!   `Skyfront`, `Crop`, `Settler`, `Mire`, `Rune`, `Industry` (with paid
//!   `CraftReceipt` witness verification), `CalamityTranscript` (`CAL1`/`CAL2`
//!   including `V020` aimed `burst` & cooldown), `EraHistory` (including
//!   `AgeCycle`), `NexusCursor` (`AXC1`, `MAX_CURSOR_TICK = 1_048_576`),
//!   `RealmHistory`, `CivicFlight`, `Identity`, `PresentationCursor`,
//!   `Tornado`, `Footbridge`, and `Ruleset`.
//!
//! Explicitly fail-closed (never silently dropped or reset):
//! - `civic_expansion_history`, `has_migration_history()`, `farmhand_history`,
//!   and `has_caravan_history()` (detached proofs exist in
//!   `staged_civic_policy`, `staged_farmhands`, `staged_migrant_*`, and
//!   `local_caravan_stage`, but are not installed into `World`).
//! - `CAL1`/`CAL2` defender hits or defender strikes invalidate the tape and
//!   fail closed with `UnsupportedHistory`.
//! - `side == 256` is explicitly excluded from portable `ABW1` (only `16..=128`
//!   are supported; `local_segment` remains a `#[cfg(test)]`-only 256x256
//!   experiment).
//! - `local_checkpoint_payload` (`ACP1`) remains the app-private fast-resume
//!   cache paired strictly to `ABJ1`/`ABJ2` and is never used for `ABW1`.
//! - `World::geology` is a display-only `OnceCell` derived from `seed`.

use crate::{
    checkpoint_sections::Binding,
    industry::{CraftReceipt, RECEIPT_BYTES},
    journal::{self, Entry, Journal, JournalError},
    nexus_cursor::MAX_CURSOR_TICK,
    staged_world_checkpoint::capture_staged_world,
    staged_world_install::reopen_world_with_journal,
    Preset, Ruleset, World,
};
use eidolith::nexus::crc32_ieee;
use std::{cell::RefCell, collections::BTreeSet};

pub const MAGIC: &[u8; 4] = b"ABD1";
pub const HEADER_BYTES: usize = 44;
pub const FOOTER_BYTES: usize = 4;
pub const MAX_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_SUFFIX_TICKS: u64 = 2048;
pub const MAX_SUFFIX_COMMANDS: usize = 4096;
pub const MAX_PAID_RECEIPTS: usize = 36;
pub const MAX_DURABLE_TICK: u64 = MAX_CURSOR_TICK;
pub const MIN_SIDE: u16 = 16;
pub const MAX_SIDE: u16 = 128;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DurableAnchor {
    pub(crate) tick: u64,
    pub(crate) checkpoint: Vec<u8>,
    pub(crate) paid_receipts: Vec<CraftReceipt>,
}

impl DurableAnchor {
    pub(crate) fn capture(
        world: &World,
        preset: Preset,
        ruleset: Ruleset,
    ) -> Result<Self, JournalError> {
        let side = world.side();
        if !(MIN_SIDE..=MAX_SIDE).contains(&side) {
            return Err(JournalError::Limit);
        }
        let tick = world.tick();
        if tick > MAX_DURABLE_TICK {
            return Err(JournalError::Limit);
        }
        let mut paid: Vec<CraftReceipt> = world.craft_receipts().to_vec();
        if paid.len() > MAX_PAID_RECEIPTS {
            return Err(JournalError::Limit);
        }
        paid.sort_unstable_by_key(|r| (r.tick, r.town_id, r.tier as u8));
        if paid
            .windows(2)
            .any(|pair| pair[0].encode() == pair[1].encode())
        {
            return Err(JournalError::WorldMismatch);
        }
        let checkpoint = capture_staged_world(world).map_err(|_| JournalError::Limit)?;
        let binding = Binding {
            seed: world.seed(),
            side,
            tick,
        };
        // Verify cold reopen and canonical recapture before allowing anchor
        // installation or retiring any journal prefix.
        let probe = reopen_anchored(&checkpoint, binding, preset, ruleset, &paid)?;
        if probe.canonical_bytes()? != world.canonical_bytes()? {
            return Err(JournalError::WorldMismatch);
        }
        let recaptured = capture_staged_world(&probe).map_err(|_| JournalError::Limit)?;
        if recaptured != checkpoint {
            return Err(JournalError::WorldMismatch);
        }
        Ok(Self {
            tick,
            checkpoint,
            paid_receipts: paid,
        })
    }
}

fn reopen_anchored(
    checkpoint: &[u8],
    binding: Binding,
    preset: Preset,
    ruleset: Ruleset,
    paid: &[CraftReceipt],
) -> Result<World, JournalError> {
    let mut expected_keys = BTreeSet::new();
    for receipt in paid {
        if receipt.tick > binding.tick || !expected_keys.insert(receipt.encode()) {
            return Err(JournalError::Envelope);
        }
    }
    let remaining = RefCell::new(expected_keys);
    let verify = |receipt: &CraftReceipt| remaining.borrow_mut().remove(&receipt.encode());
    // Construct a minimal anchored dummy journal flag so footbridge decks built
    // before the anchor tick remain valid without requiring retired entries.
    let probe_journal = Journal::anchored_probe(binding.seed, preset, binding.side, ruleset, binding.tick);
    let world = reopen_world_with_journal(
        checkpoint,
        binding,
        preset,
        Some(&verify),
        Some(&probe_journal),
    )
    .map_err(|_| JournalError::Envelope)?;
    if !remaining.into_inner().is_empty() {
        return Err(JournalError::Envelope);
    }
    if world.seed() != binding.seed
        || world.side() != binding.side
        || world.preset != preset
        || world.ruleset() != ruleset
        || world.tick() != binding.tick
    {
        return Err(JournalError::WorldMismatch);
    }
    Ok(world)
}

pub(crate) fn suffix_budget_ok(side: u16, anchor_tick: u64, terminal_tick: u64) -> bool {
    if !(MIN_SIDE..=MAX_SIDE).contains(&side)
        || anchor_tick > terminal_tick
        || terminal_tick > MAX_DURABLE_TICK
    {
        return false;
    }
    let span = terminal_tick - anchor_tick;
    span <= MAX_SUFFIX_TICKS
        && span.saturating_mul(u64::from(side).pow(2)) <= journal::MAX_CELL_STEPS
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn encode_abw1(
    seed: u64,
    side: u16,
    preset: Preset,
    ruleset: Ruleset,
    anchor: &DurableAnchor,
    terminal_tick: u64,
    entries: &[Entry],
    imports: usize,
) -> Result<Vec<u8>, JournalError> {
    if !suffix_budget_ok(side, anchor.tick, terminal_tick)
        || entries.len() > MAX_SUFFIX_COMMANDS
        || anchor.paid_receipts.len() > MAX_PAID_RECEIPTS
    {
        return Err(JournalError::Limit);
    }
    let paid_bytes = anchor.paid_receipts.len() * RECEIPT_BYTES;
    let suffix_bytes = entries.len() * journal::RECORD + imports * journal::CARD_BYTES;
    let total = HEADER_BYTES
        .checked_add(paid_bytes)
        .and_then(|n| n.checked_add(anchor.checkpoint.len()))
        .and_then(|n| n.checked_add(suffix_bytes))
        .and_then(|n| n.checked_add(FOOTER_BYTES))
        .filter(|&n| n <= MAX_BYTES)
        .ok_or(JournalError::Limit)?;

    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&seed.to_le_bytes());
    out.extend_from_slice(&side.to_le_bytes());
    out.push(journal::encode_preset(preset));
    out.push(ruleset as u8);
    out.extend_from_slice(&anchor.tick.to_le_bytes());
    out.extend_from_slice(&terminal_tick.to_le_bytes());
    out.extend_from_slice(&(anchor.checkpoint.len() as u32).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    out.extend_from_slice(&(anchor.paid_receipts.len() as u16).to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // flags = 0

    for receipt in &anchor.paid_receipts {
        out.extend_from_slice(&receipt.encode());
    }
    out.extend_from_slice(&anchor.checkpoint);
    for &e in entries {
        out.extend_from_slice(&journal::encode_entry_bytes(e));
        if let journal::Command::Import { card, .. } = &e.command {
            out.extend_from_slice(card);
        }
    }
    let crc = crc32_ieee(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    debug_assert_eq!(out.len(), total);
    Ok(out)
}

pub(crate) fn reopen_abw1(bytes: &[u8]) -> Result<(Journal, World), JournalError> {
    if !(HEADER_BYTES + FOOTER_BYTES..=MAX_BYTES).contains(&bytes.len()) || &bytes[..4] != MAGIC {
        return Err(JournalError::Envelope);
    }
    let end = bytes.len() - FOOTER_BYTES;
    let stored_crc = u32::from_le_bytes(
        bytes[end..]
            .try_into()
            .map_err(|_| JournalError::Envelope)?,
    );
    if crc32_ieee(&bytes[..end]) != stored_crc {
        return Err(JournalError::Checksum);
    }
    let read_u16 = |at: usize| u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap());
    let read_u32 = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let read_u64 = |at: usize| u64::from_le_bytes(bytes[at..at + 8].try_into().unwrap());

    let seed = read_u64(4);
    let side = read_u16(12);
    let preset = journal::decode_preset(bytes[14])?;
    let ruleset = Ruleset::from_byte(bytes[15]).ok_or(JournalError::Envelope)?;
    let anchor_tick = read_u64(16);
    let terminal_tick = read_u64(24);
    let checkpoint_len = read_u32(32) as usize;
    let command_count = read_u32(36) as usize;
    let paid_count = usize::from(read_u16(40));
    let flags = read_u16(42);

    if flags != 0
        || !suffix_budget_ok(side, anchor_tick, terminal_tick)
        || command_count > MAX_SUFFIX_COMMANDS
        || paid_count > MAX_PAID_RECEIPTS
        || checkpoint_len == 0
    {
        return Err(JournalError::Envelope);
    }

    let paid_start = HEADER_BYTES;
    let checkpoint_start = paid_start
        .checked_add(paid_count * RECEIPT_BYTES)
        .ok_or(JournalError::Envelope)?;
    let suffix_start = checkpoint_start
        .checked_add(checkpoint_len)
        .filter(|&n| n <= end)
        .ok_or(JournalError::Envelope)?;

    let mut paid_receipts = Vec::with_capacity(paid_count);
    let mut prev_key: Option<(u64, u32, u8)> = None;
    for row in bytes[paid_start..checkpoint_start].chunks_exact(RECEIPT_BYTES) {
        let receipt = CraftReceipt::decode(row).ok_or(JournalError::Envelope)?;
        let key = (receipt.tick, receipt.town_id, receipt.tier as u8);
        if receipt.tick > anchor_tick || prev_key.is_some_and(|p| key <= p) {
            return Err(JournalError::Envelope);
        }
        prev_key = Some(key);
        paid_receipts.push(receipt);
    }

    let checkpoint = bytes[checkpoint_start..suffix_start].to_vec();
    let mut pos = suffix_start;
    let mut entries = Vec::new();
    entries
        .try_reserve_exact(command_count)
        .map_err(|_| JournalError::Limit)?;
    let mut imports = 0usize;
    let mut prev_tick = anchor_tick;
    for _ in 0..command_count {
        let head = bytes[..end]
            .get(pos..pos + journal::RECORD)
            .ok_or(JournalError::Envelope)?;
        pos += journal::RECORD;
        let e = if head[8] == journal::IMPORT_TAG {
            let card = bytes[..end]
                .get(pos..pos + journal::CARD_BYTES)
                .ok_or(JournalError::Envelope)?
                .try_into()
                .map_err(|_| JournalError::Envelope)?;
            pos += journal::CARD_BYTES;
            imports += 1;
            let e = Entry {
                tick: u64::from_le_bytes(head[0..8].try_into().unwrap()),
                command: journal::Command::Import {
                    x: u16::from_le_bytes(head[9..11].try_into().unwrap()),
                    y: u16::from_le_bytes(head[11..13].try_into().unwrap()),
                    card,
                },
            };
            if journal::encode_entry_bytes(e) != head {
                return Err(JournalError::InvalidRecord);
            }
            e
        } else {
            journal::decode_entry_bytes(head)?
        };
        if e.tick < prev_tick || e.tick > terminal_tick {
            return Err(JournalError::InvalidRecord);
        }
        prev_tick = e.tick;
        journal::validate_command_for_ruleset(e.command, side, ruleset)?;
        entries.push(e);
    }
    if pos != end {
        return Err(JournalError::Envelope);
    }

    let binding = Binding {
        seed,
        side,
        tick: anchor_tick,
    };
    let mut world = reopen_anchored(&checkpoint, binding, preset, ruleset, &paid_receipts)?;
    for &e in &entries {
        while world.tick() < e.tick {
            world.advance()?;
        }
        journal::apply_entry(&mut world, e)?;
    }
    while world.tick() < terminal_tick {
        world.advance()?;
    }
    world.take_sound_events();

    let anchor = DurableAnchor {
        tick: anchor_tick,
        checkpoint,
        paid_receipts,
    };
    let journal = Journal::from_abw1(seed, preset, side, ruleset, terminal_tick, anchor, entries, imports);
    Ok((journal, world))
}
