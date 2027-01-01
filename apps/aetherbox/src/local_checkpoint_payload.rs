//! Optional Android host cache payload. There is no file or platform access
//! here. Authentication of the exact slot, journal bytes and this payload
//! belongs to the platform app-private storage boundary; this frame is not
//! an external save format and its bounds are not an authentication check.
use crate::{
    checkpoint_sections::{Binding, MAX_ENVELOPE_BYTES},
    industry::{CraftReceipt, RECEIPT_BYTES},
    journal::{Journal, JournalError},
    staged_world_checkpoint::{capture_staged_world, StagedWorldError},
    staged_world_install::{reopen_world_with_journal, InstallError},
    World,
};
use std::{cell::RefCell, collections::BTreeSet, fmt};

const MAGIC: &[u8; 4] = b"ACP1";
const HEADER: usize = 12;
const MAX_PAID: usize = 36;
pub const MAX_PAYLOAD_BYTES: usize = HEADER + MAX_PAID * RECEIPT_BYTES + MAX_ENVELOPE_BYTES;

#[derive(Debug)]
pub enum LocalPayloadError {
    Unauthenticated,
    Frame,
    Binding,
    PaidWitness,
    Journal(JournalError),
    Capture(StagedWorldError),
    Resume(InstallError),
}

impl fmt::Display for LocalPayloadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "local checkpoint payload: {self:?}")
    }
}
impl std::error::Error for LocalPayloadError {}

// Only the two independently qualified journal versions use this fast path.
fn supported_local_journal(bytes: &[u8]) -> bool {
    bytes.starts_with(b"ABJ1") || bytes.starts_with(b"ABJ2")
}

/// Capture while the actual owner is paused and the matching live journal
/// is serialized. Do not build a paid witness from decoded cache sections.
pub fn capture_local_payload(
    world: &World,
    journal: &Journal,
) -> Result<Vec<u8>, LocalPayloadError> {
    let portable = journal.encode();
    if portable.starts_with(b"ABJF") {
        return crate::frontier_checkpoint::freeze(world, &portable).ok_or(LocalPayloadError::Binding);
    }
    if !supported_local_journal(&portable) {
        return Err(LocalPayloadError::Binding);
    }
    let description = Journal::describe(&portable).map_err(LocalPayloadError::Journal)?;
    if description.seed != world.seed()
        || description.side != world.side()
        || description.terminal_tick != world.tick()
        || description.preset != world.preset
    {
        return Err(LocalPayloadError::Binding);
    }
    if journal.tornado_casts()
        != world
            .tornadoes()
            .map_or(0, crate::tornadoes::Tornadoes::cast_count)
    {
        return Err(LocalPayloadError::Binding);
    }
    if !world.footbridges().map_or_else(
        || journal.footbridge_builds().next().is_none(),
        |decks| decks.matches_builds(journal.footbridge_builds()),
    ) {
        return Err(LocalPayloadError::Binding);
    }
    let paid = world.craft_receipts();
    if paid.len() > MAX_PAID {
        return Err(LocalPayloadError::PaidWitness);
    }
    let snapshot = capture_staged_world(world).map_err(LocalPayloadError::Capture)?;
    if snapshot.len() > MAX_ENVELOPE_BYTES {
        return Err(LocalPayloadError::Frame);
    }
    let mut out = Vec::with_capacity(HEADER + paid.len() * RECEIPT_BYTES + snapshot.len());
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(snapshot.len() as u32).to_le_bytes());
    out.extend_from_slice(&(paid.len() as u16).to_le_bytes());
    out.extend_from_slice(&[0; 2]);
    for receipt in paid {
        out.extend_from_slice(&receipt.encode());
    }
    out.extend_from_slice(&snapshot);
    Ok(out)
}

/// The host must authenticate the exact two arrays together against their
/// app-private slot before opting in. A failed optional cache never changes
/// the journal, paid resources, or current World; the caller replays ABJ.
/// NEXUS is bound to the calling thread; commit/adopt only on this owner.
pub fn reopen_local_payload(
    journal_bytes: &[u8],
    payload: &[u8],
    authenticated_pair: impl FnOnce(&[u8], &[u8]) -> bool,
) -> Result<(Journal, World), LocalPayloadError> {
    if journal_bytes.starts_with(b"ABJF") {
        if !(12..=crate::frontier_checkpoint::MAX).contains(&payload.len()) || !payload.starts_with(b"AFP1") {
            return Err(LocalPayloadError::Frame);
        }
        if !authenticated_pair(journal_bytes, payload) {
            return Err(LocalPayloadError::Unauthenticated);
        }
        return crate::frontier_checkpoint::thaw(journal_bytes, payload).ok_or(LocalPayloadError::Frame);
    }
    // Other journal formats retain full replay.
    if !supported_local_journal(journal_bytes) {
        return Err(LocalPayloadError::Binding);
    }
    if !(HEADER..=MAX_PAYLOAD_BYTES).contains(&payload.len()) {
        return Err(LocalPayloadError::Frame);
    }
    if !authenticated_pair(journal_bytes, payload) {
        return Err(LocalPayloadError::Unauthenticated);
    }
    if &payload[..4] != MAGIC || payload[10..12] != [0; 2] {
        return Err(LocalPayloadError::Frame);
    }
    let snapshot_len = u32::from_le_bytes(payload[4..8].try_into().unwrap()) as usize;
    let count = u16::from_le_bytes(payload[8..10].try_into().unwrap()) as usize;
    if count > MAX_PAID || !(28..=MAX_ENVELOPE_BYTES).contains(&snapshot_len) {
        return Err(LocalPayloadError::Frame);
    }
    let snapshot_at = HEADER + count * RECEIPT_BYTES;
    if snapshot_at + snapshot_len != payload.len() {
        return Err(LocalPayloadError::Frame);
    }
    let (journal, description) =
        Journal::parse_for_local_cache(journal_bytes).map_err(LocalPayloadError::Journal)?;
    // CIV1/2 cannot carry any existing land-caravan ledger (including
    // terminal history). A mismatched cache must not bypass that guard.
    if journal.has_land_caravans() {
        return Err(LocalPayloadError::Binding);
    }
    let binding = Binding {
        seed: description.seed,
        side: description.side,
        tick: description.terminal_tick,
    };
    let mut records = BTreeSet::new();
    for row in payload[HEADER..snapshot_at].chunks_exact(RECEIPT_BYTES) {
        let receipt = CraftReceipt::decode(row).ok_or(LocalPayloadError::PaidWitness)?;
        if receipt.tick > binding.tick || !records.insert(receipt.encode()) {
            return Err(LocalPayloadError::PaidWitness);
        }
    }
    let witnesses = RefCell::new(records);
    let witness = |receipt: &CraftReceipt| witnesses.borrow_mut().remove(&receipt.encode());
    let world = reopen_world_with_journal(
        &payload[snapshot_at..],
        binding,
        description.preset,
        Some(&witness),
        Some(&journal),
    )
    .map_err(LocalPayloadError::Resume)?;
    if journal.tornado_casts()
        != world
            .tornadoes()
            .map_or(0, crate::tornadoes::Tornadoes::cast_count)
    {
        return Err(LocalPayloadError::Binding);
    }
    if !witnesses.into_inner().is_empty() {
        return Err(LocalPayloadError::PaidWitness);
    }
    Ok((journal, world))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{journal::Command, Preset, Tool};

    #[test]
    fn app_cache_reopens_exact_journal_and_preserves_continued_commands() {
        let mut world = World::new(9, Preset::BoxWorld, 32).unwrap();
        let mut journal = Journal::new(9, Preset::BoxWorld, 32).unwrap();
        journal
            .commit(
                &mut world,
                Command::Terrain {
                    x: 10,
                    y: 10,
                    tool: Tool::Rain,
                },
            )
            .unwrap();
        for _ in 0..7 {
            journal.advance(&mut world).unwrap();
        }
        let abj = journal.encode();
        let local = capture_local_payload(&world, &journal).unwrap();
        let (mut cold_journal, mut cold_world) =
            reopen_local_payload(&abj, &local, |b, p| b == abj && p == local).unwrap();
        assert_eq!(abj, cold_journal.encode());
        for _ in 0..3 {
            cold_journal.advance(&mut cold_world).unwrap();
            journal.advance(&mut world).unwrap();
        }
        assert_eq!(journal.encode(), cold_journal.encode());
        let (_, oracle) = Journal::reopen(&journal.encode()).unwrap();
        assert_eq!(
            cold_world.canonical_bytes().unwrap(),
            oracle.canonical_bytes().unwrap()
        );
        assert!(matches!(
            reopen_local_payload(&abj, &local, |_, _| false),
            Err(LocalPayloadError::Unauthenticated)
        ));
        let other = Journal::new(9, Preset::Ring, 32).unwrap().encode();
        assert!(reopen_local_payload(&other, &local, |_, _| true).is_err());
        assert!(Journal::reopen(&abj).is_ok());
    }
}
