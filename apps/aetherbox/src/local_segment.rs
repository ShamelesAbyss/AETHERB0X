//! Internal checkpoint + suffix experiment. No disk format, ABJ extension,
//! renderer save, or public World constructor. One Native World owns all
//! mutations while attached; anchors come only from that authority.
use super::{apply, check_command, Command, Entry, JournalError, Receipt};
use crate::{
    checkpoint_sections::Binding,
    industry::CraftReceipt,
    nexus_cursor::MAX_CURSOR_TICK,
    staged_world_checkpoint::{capture_staged_world, StagedWorldError},
    staged_world_install::{reopen_world, InstallError},
    Preset, World, WorldError,
};

const MAX_SEGMENT_TICKS: u64 = 128;
const MAX_SEGMENT_COMMANDS: usize = 256;
const MAX_PAID_RECEIPTS: usize = 12 * 3;

#[derive(Debug)]
pub(super) enum SegmentError {
    Binding,
    Limit,
    NoProgress,
    Capture(StagedWorldError),
    Install(InstallError),
    Command(JournalError),
    World(WorldError),
    ReplayDiverged,
}
impl std::fmt::Display for SegmentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Capture(e) => write!(f, "segment capture: {e}"),
            Self::Install(e) => write!(f, "segment restore: {e}"),
            Self::Command(e) => write!(f, "segment command: {e}"),
            Self::World(e) => write!(f, "segment simulation: {e:?}"),
            other => write!(f, "{other:?}"),
        }
    }
}

struct Anchor {
    binding: Binding,
    preset: Preset,
    bytes: Vec<u8>,
    /// Owned copies from the verified live authority, never interpreted from
    /// incoming wire bytes and never re-debited during cold restore.
    paid: Vec<CraftReceipt>,
}
impl Anchor {
    fn capture(source: &World) -> Result<(Self, World), SegmentError> {
        if source.side() != 256 {
            return Err(SegmentError::Binding);
        }
        if source.tick() > MAX_CURSOR_TICK || source.craft_receipts().len() > MAX_PAID_RECEIPTS {
            return Err(SegmentError::Limit);
        }
        let anchor = Self {
            binding: Binding {
                seed: source.seed(),
                side: source.side(),
                tick: source.tick(),
            },
            preset: source.preset,
            bytes: capture_staged_world(source).map_err(SegmentError::Capture)?,
            paid: source.craft_receipts().to_vec(),
        };
        let context = anchor.reopen()?;
        // Canonical bytes do not cover every staged observable; also require
        // exact recapture of the owned anchor before allowing retirement.
        if context.canonical_bytes().map_err(SegmentError::World)?
            != source.canonical_bytes().map_err(SegmentError::World)?
            || capture_staged_world(&context).map_err(SegmentError::Capture)? != anchor.bytes
        {
            return Err(SegmentError::ReplayDiverged);
        }
        Ok((anchor, context))
    }

    fn reopen(&self) -> Result<World, SegmentError> {
        let verify = |receipt: &CraftReceipt| self.paid.contains(receipt);
        let world = reopen_world(&self.bytes, self.binding, self.preset, Some(&verify))
            .map_err(SegmentError::Install)?;
        if !self.same_binding(&world)
            || world.tick() != self.binding.tick
            || world.craft_receipts() != self.paid
        {
            return Err(SegmentError::ReplayDiverged);
        }
        Ok(world)
    }

    fn same_binding(&self, world: &World) -> bool {
        (world.seed(), world.side(), world.preset)
            == (self.binding.seed, self.binding.side, self.preset)
    }
}

#[derive(Clone, Copy)]
struct Logged {
    entry: Entry,
    receipt: Receipt,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct SegmentStats {
    pub anchor_tick: u64,
    pub tick: u64,
    pub actions: usize,
    pub rollovers: u32,
}

/// Qualifier of the exact-256 experimental owner, not global/unlimited saves.
/// The immutable World view does not permit bypassing accepted suffix order.
pub(super) struct LocalSegment {
    anchor: Anchor,
    current: World,
    terminal_tick: u64,
    entries: Vec<Logged>,
    rollovers: u32,
    failed: bool,
    max_ticks: u64,
    max_commands: usize,
}

impl LocalSegment {
    pub(super) fn capture(source: &World) -> Result<Self, SegmentError> {
        let (anchor, current) = Anchor::capture(source)?;
        Ok(Self {
            terminal_tick: anchor.binding.tick,
            anchor,
            current,
            entries: Vec::new(),
            rollovers: 0,
            failed: false,
            max_ticks: MAX_SEGMENT_TICKS,
            max_commands: MAX_SEGMENT_COMMANDS,
        })
    }

    pub(super) fn world(&self) -> &World {
        &self.current
    }
    pub(super) fn stats(&self) -> SegmentStats {
        SegmentStats {
            anchor_tick: self.anchor.binding.tick,
            tick: self.terminal_tick,
            actions: self.entries.len(),
            rollovers: self.rollovers,
        }
    }

    fn ensure_live(&self) -> Result<(), SegmentError> {
        if self.failed {
            return Err(SegmentError::ReplayDiverged);
        }
        if !self.anchor.same_binding(&self.current) || self.current.tick() != self.terminal_tick {
            return Err(SegmentError::Binding);
        }
        Ok(())
    }

    pub(super) fn commit(&mut self, command: Command) -> Result<Receipt, SegmentError> {
        self.ensure_live()?;
        if self.entries.len() >= self.max_commands {
            return Err(SegmentError::Limit);
        }
        check_command(command, self.anchor.binding.side).map_err(SegmentError::Command)?;
        self.entries
            .try_reserve(1)
            .map_err(|_| SegmentError::Limit)?;
        let entry = Entry {
            tick: self.terminal_tick,
            command,
        };
        match apply(&mut self.current, entry) {
            Ok(receipt) => {
                self.entries.push(Logged { entry, receipt });
                Ok(receipt)
            }
            Err(error) => {
                self.recover()?;
                Err(SegmentError::Command(error))
            }
        }
    }

    pub(super) fn advance(&mut self) -> Result<(), SegmentError> {
        self.ensure_live()?;
        let next = self
            .terminal_tick
            .checked_add(1)
            .ok_or(SegmentError::Limit)?;
        if next > MAX_CURSOR_TICK || next - self.anchor.binding.tick > self.max_ticks {
            return Err(SegmentError::Limit);
        }
        if let Err(error) = self.current.advance() {
            self.recover()?;
            return Err(SegmentError::World(error));
        }
        if self.current.tick() != next {
            self.recover()?;
            return Err(SegmentError::ReplayDiverged);
        }
        self.terminal_tick = next;
        Ok(())
    }

    fn recover(&mut self) -> Result<(), SegmentError> {
        // If an engine operation ever fails after mutating a prefix, don't
        // retain that partial commit. Restoring here can reset ephemeral FX,
        // as documented by reopen_world; it restores authoritative state.
        match self.replay() {
            Ok(world) => {
                self.current = world;
                Ok(())
            }
            Err(_) => {
                self.failed = true;
                Err(SegmentError::ReplayDiverged)
            }
        }
    }

    fn replay(&self) -> Result<World, SegmentError> {
        if self.terminal_tick < self.anchor.binding.tick
            || self.terminal_tick > MAX_CURSOR_TICK
            || self.terminal_tick - self.anchor.binding.tick > self.max_ticks
            || self.entries.len() > self.max_commands
        {
            return Err(SegmentError::Limit);
        }
        let mut w = self.anchor.reopen()?;
        for row in &self.entries {
            if row.entry.tick < w.tick() || row.entry.tick > self.terminal_tick {
                return Err(SegmentError::ReplayDiverged);
            }
            check_command(row.entry.command, self.anchor.binding.side)
                .map_err(SegmentError::Command)?;
            replay_to(&mut w, row.entry.tick)?;
            let got = apply(&mut w, row.entry).map_err(SegmentError::Command)?;
            if got != row.receipt {
                return Err(SegmentError::ReplayDiverged);
            }
        }
        replay_to(&mut w, self.terminal_tick)?;
        Ok(w)
    }

    pub(super) fn reopen(&self) -> Result<World, SegmentError> {
        self.ensure_live()?;
        let cold = self.replay()?;
        if cold.canonical_bytes().map_err(SegmentError::World)?
            != self
                .current
                .canonical_bytes()
                .map_err(SegmentError::World)?
        {
            return Err(SegmentError::ReplayDiverged);
        }
        Ok(cold)
    }

    pub(super) fn rollover(&mut self) -> Result<(), SegmentError> {
        self.ensure_live()?;
        if self.entries.is_empty() && self.anchor.binding.tick == self.terminal_tick {
            return Err(SegmentError::NoProgress);
        }
        let count = self.rollovers.checked_add(1).ok_or(SegmentError::Limit)?;
        let replayed = self.reopen()?;
        let (replacement, _) = Anchor::capture(&replayed)?;
        if replacement.bytes
            != capture_staged_world(&self.current).map_err(SegmentError::Capture)?
        {
            return Err(SegmentError::ReplayDiverged);
        }
        self.anchor = replacement;
        self.entries.clear();
        self.rollovers = count;
        Ok(())
    }
}

fn replay_to(world: &mut World, target: u64) -> Result<(), SegmentError> {
    let start = world.tick();
    if target < start || target - start > MAX_SEGMENT_TICKS {
        return Err(SegmentError::Limit);
    }
    for tick in start..target {
        world.advance().map_err(SegmentError::World)?;
        if world.tick() != tick + 1 {
            return Err(SegmentError::ReplayDiverged);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{civilizations::Culture, journal::Journal, Tool};
    use eidolith::entropy::EntropyMaterial;

    fn paint(x: u16, y: u16, m: EntropyMaterial) -> Command {
        Command::Terrain {
            x,
            y,
            tool: Tool::Paint(m),
        }
    }

    #[test]
    fn local_256_suffix_reopens_and_rolls_with_same_tick_last_writer_at_far_edge() {
        const SEED: u64 = 31;
        assert!(Journal::new(SEED, Preset::BoxWorld, 256).is_err());
        assert!(World::new(SEED, Preset::BoxWorld, 256).is_err());
        let mut source = World::new_native_realm(SEED, Preset::BoxWorld, 256).unwrap();
        source.found(Culture::Dawnfolk, 128, 128).unwrap();
        let original = source.canonical_bytes().unwrap();
        let mut local = LocalSegment::capture(&source).unwrap();
        local.max_ticks = 2;
        local.max_commands = 3;

        assert!(matches!(local.rollover(), Err(SegmentError::NoProgress)));
        let bad = paint(256, 255, EntropyMaterial::Soil);
        assert!(matches!(
            local.commit(bad),
            Err(SegmentError::Command(JournalError::InvalidRecord))
        ));
        // Structurally valid, rejected by actual World authority. Recover
        // from the owned capture without retaining any suffix or effect.
        assert!(matches!(
            local.commit(Command::Fortify(99)),
            Err(SegmentError::Command(JournalError::World(_)))
        ));
        assert_eq!(local.world().canonical_bytes().unwrap(), original);
        assert_eq!(local.stats().actions, 0);
        assert_eq!(source.canonical_bytes().unwrap(), original);

        for (first, last) in [
            (EntropyMaterial::Soil, EntropyMaterial::Stone),
            (EntropyMaterial::Timber, EntropyMaterial::Sand),
        ] {
            local.advance().unwrap();
            local.advance().unwrap();
            assert_eq!(
                local.commit(paint(255, 255, first)).unwrap(),
                Receipt::Terrain
            );
            assert_eq!(
                local.commit(paint(255, 255, last)).unwrap(),
                Receipt::Terrain
            );
            assert_eq!(
                local
                    .commit(paint(254, 255, EntropyMaterial::Soil))
                    .unwrap(),
                Receipt::Terrain
            );
            let before = local.world().canonical_bytes().unwrap();
            let stats = local.stats();
            assert!(matches!(local.advance(), Err(SegmentError::Limit)));
            assert!(matches!(
                local.commit(paint(255, 255, first)),
                Err(SegmentError::Limit)
            ));
            assert_eq!(local.stats(), stats);
            assert_eq!(local.world().canonical_bytes().unwrap(), before);
            let cold = local.reopen().unwrap();
            assert_eq!(cold.canonical_bytes().unwrap(), before);
            assert_eq!(cold.cell(255, 255).unwrap().material, last);
            local.rollover().unwrap();
            assert_eq!(local.stats().anchor_tick, stats.tick);
            assert_eq!(local.stats().actions, 0);
            assert_eq!(local.reopen().unwrap().canonical_bytes().unwrap(), before);
        }
        assert_eq!(
            local.stats(),
            SegmentStats {
                anchor_tick: 4,
                tick: 4,
                actions: 0,
                rollovers: 2
            }
        );
    }

    #[test]
    fn binding_or_tampered_receipt_refusal_does_not_replace_the_live_world() {
        let source = World::new_native_realm(7, Preset::BoxWorld, 256).unwrap();
        let mut local = LocalSegment::capture(&source).unwrap();
        local
            .commit(paint(255, 255, EntropyMaterial::Stone))
            .unwrap();
        let snapshot = local.world().canonical_bytes().unwrap();
        let binding = local.anchor.binding;
        local.anchor.binding.seed ^= 1;
        assert!(matches!(local.reopen(), Err(SegmentError::Binding)));
        assert!(matches!(local.rollover(), Err(SegmentError::Binding)));
        local.anchor.binding = binding;
        local.entries[0].receipt = Receipt::Fortified;
        let stats = local.stats();
        assert!(matches!(local.reopen(), Err(SegmentError::ReplayDiverged)));
        assert!(matches!(
            local.rollover(),
            Err(SegmentError::ReplayDiverged)
        ));
        assert_eq!(local.world().canonical_bytes().unwrap(), snapshot);
        assert_eq!(local.stats(), stats);
        assert!(matches!(
            LocalSegment::capture(&World::new(7, Preset::BoxWorld, 32).unwrap()),
            Err(SegmentError::Binding)
        ));
    }
}
