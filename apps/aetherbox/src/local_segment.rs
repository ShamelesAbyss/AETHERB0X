//! Internal checkpoint + suffix experiment. No production disk format, ABJ extension,
//! renderer save, or public World constructor. One Native World owns all
//! mutations while attached; anchors come only from that authority.
use super::{apply, check_command, Command, Entry, JournalError, Receipt};
use crate::{
    checkpoint_sections::Binding,
    industry::CraftReceipt,
    nexus_cursor::MAX_CURSOR_TICK,
    staged_world_checkpoint::{
        capture_modern_world_for_test, capture_staged_world, StagedWorldError,
    },
    staged_world_install::{reopen_modern_for_test, reopen_world, InstallError},
    Preset, Ruleset, World, WorldError,
};

const MAX_SEGMENT_TICKS: u64 = 128;
const MAX_SEGMENT_COMMANDS: usize = 256;
#[cfg(test)]
const MAX_PAID_RECEIPTS: usize = 12 * 3;

#[derive(Debug)]
pub(super) enum SegmentError {
    Binding,
    Limit,
    #[cfg(test)]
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

fn capture_anchor_bytes(world: &World, active_calamity_test: bool) -> Result<Vec<u8>, SegmentError> {
    let result = match (world.side(), world.ruleset()) {
        (256, Ruleset::V010) => capture_staged_world(world),
        (128, Ruleset::V020) => {
            if !world.craft_receipts().is_empty() {
                return Err(SegmentError::Binding);
            }
            let calamities = world.calamities();
            if !calamities.encounters().is_empty() || !calamities.projectiles().is_empty() {
                // The historical detached private profiles are still idle CAL2.
                // The isolated regression can exercise one authored boss with
                // actual CAL2 validation, never an unrecorded production tape.
                if !(cfg!(test) && active_calamity_test)
                    || calamities.encounters().len() != 1
                    || calamities.encounters()[0].kind != crate::calamities::CalamityKind::Flintskitter
                {
                    return Err(SegmentError::Binding);
                }
            }
            capture_modern_world_for_test(world)
        }
        _ => return Err(SegmentError::Binding),
    };
    result.map_err(SegmentError::Capture)
}

struct Anchor {
    binding: Binding,
    preset: Preset,
    ruleset: Ruleset,
    active_calamity_test: bool,
    bytes: Vec<u8>,
    /// Owned copies from the verified live authority, never interpreted from
    /// incoming wire bytes and never re-debited during cold restore.
    paid: Vec<CraftReceipt>,
}
impl Anchor {
    #[cfg(test)]
    fn capture(source: &World, active_calamity_test: bool) -> Result<(Self, World), SegmentError> {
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
            ruleset: source.ruleset(),
            active_calamity_test,
            bytes: capture_anchor_bytes(source, active_calamity_test)?,
            paid: source.craft_receipts().to_vec(),
        };
        let context = anchor.reopen()?;
        // Canonical bytes do not cover every staged observable; also require
        // exact recapture of the owned anchor before allowing retirement.
        if context.canonical_bytes().map_err(SegmentError::World)?
            != source.canonical_bytes().map_err(SegmentError::World)?
            || capture_anchor_bytes(&context, active_calamity_test)? != anchor.bytes
        {
            return Err(SegmentError::ReplayDiverged);
        }
        Ok((anchor, context))
    }

    fn reopen(&self) -> Result<World, SegmentError> {
        let verify = |receipt: &CraftReceipt| self.paid.contains(receipt);
        let world = match (self.binding.side, self.ruleset) {
            (256, Ruleset::V010) => {
                reopen_world(&self.bytes, self.binding, self.preset, Some(&verify))
            }
            (128, Ruleset::V020) if self.paid.is_empty() => {
                reopen_modern_for_test(&self.bytes, self.binding, self.preset)
            }
            _ => return Err(SegmentError::Binding),
        }
        .map_err(SegmentError::Install)?;
        if self.ruleset == Ruleset::V020 {
            // Independently check the decoded state has no unsupported
            // active owner and that the source profile matches byte-for-byte.
            if capture_anchor_bytes(&world, self.active_calamity_test)? != self.bytes {
                return Err(SegmentError::ReplayDiverged);
            }
        }
        if !self.same_binding(&world)
            || world.tick() != self.binding.tick
            || world.craft_receipts() != self.paid
        {
            return Err(SegmentError::ReplayDiverged);
        }
        Ok(world)
    }

    fn same_binding(&self, world: &World) -> bool {
        (world.seed(), world.side(), world.preset, world.ruleset())
            == (
                self.binding.seed,
                self.binding.side,
                self.preset,
                self.ruleset,
            )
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
    #[cfg(test)]
    max_ticks: u64,
    #[cfg(test)]
    max_commands: usize,
}

impl LocalSegment {
    #[cfg(test)]
    pub(super) fn capture(source: &World) -> Result<Self, SegmentError> {
        Self::capture_with_active_gate(source, false)
    }

    #[cfg(test)]
    fn capture_with_active_gate(source: &World, active_calamity_test: bool) -> Result<Self, SegmentError> {
        let (anchor, current) = Anchor::capture(source, active_calamity_test)?;
        Ok(Self {
            terminal_tick: anchor.binding.tick,
            anchor,
            current,
            entries: Vec::new(),
            rollovers: 0,
            failed: false,
            #[cfg(test)]
            max_ticks: MAX_SEGMENT_TICKS,
            #[cfg(test)]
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

    fn is_default_rain(command: Command) -> bool {
        matches!(
            command,
            Command::Power {
                power: crate::powers::Power::RainHalo,
                brush: None,
                ..
            }
        )
    }

    #[cfg(test)]
    pub(super) fn commit(&mut self, command: Command) -> Result<Receipt, SegmentError> {
        self.ensure_live()?;
        if self.anchor.ruleset == Ruleset::V020
            && !matches!(
                command,
                Command::Terrain {
                    tool: crate::Tool::Paint(_),
                    ..
                } | Command::Spawn { .. }
            )
            && !Self::is_default_rain(command)
            && !matches!(command, Command::AwakenGrove { .. })
        {
            return Err(SegmentError::Binding);
        }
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

    #[cfg(test)]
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

    #[cfg(test)]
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

    #[cfg(test)]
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

    #[cfg(test)]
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

    #[cfg(test)]
    pub(super) fn rollover(&mut self) -> Result<(), SegmentError> {
        self.ensure_live()?;
        if self.entries.is_empty() && self.anchor.binding.tick == self.terminal_tick {
            return Err(SegmentError::NoProgress);
        }
        let count = self.rollovers.checked_add(1).ok_or(SegmentError::Limit)?;
        let replayed = self.reopen()?;
        let active_calamity_test = self.anchor.active_calamity_test;
        let (replacement, _) = Anchor::capture(&replayed, active_calamity_test)?;
        if replacement.bytes != capture_anchor_bytes(&self.current, active_calamity_test)? {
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

    fn tap_error(error: SegmentError) -> JournalError {
        match error {
            SegmentError::Limit => JournalError::Limit,
            SegmentError::Binding | SegmentError::NoProgress => JournalError::CommandRejected,
            SegmentError::Command(error) => error,
            SegmentError::World(error) => JournalError::World(error),
            SegmentError::Capture(_) | SegmentError::Install(_) | SegmentError::ReplayDiverged => {
                JournalError::WorldMismatch
            }
        }
    }

    impl crate::presentation::TapOwner for LocalSegment {
        fn world(&self) -> &World {
            LocalSegment::world(self)
        }

        fn commit(&mut self, command: Command) -> Result<Receipt, JournalError> {
            LocalSegment::commit(self, command).map_err(tap_error)
        }

        fn advance(&mut self) -> Result<(), JournalError> {
            LocalSegment::advance(self).map_err(tap_error)
        }

        fn remaining_ticks(&self) -> u64 {
            if self.ensure_live().is_err() {
                return 0;
            }
            self.anchor
                .binding
                .tick
                .saturating_add(self.max_ticks)
                .min(MAX_CURSOR_TICK)
                .saturating_sub(self.terminal_tick)
        }
    }

    #[test]
    fn durable_tap_owner_paints_steps_refuses_and_rolls_without_a_journal() {
        use crate::{
            calamity_tape::CalamityTape,
            hud::{Action, Category, Hud, HudCommand, HudHit},
            powers::Power,
            presentation::{Tap, WorldUi},
            view::Camera,
        };
        const SIDE: u16 = 128;
        let mut source =
            World::new_with_ruleset(4507, Preset::BoxWorld, SIDE, Ruleset::V020).unwrap();
        source.calamities = CalamityTape::new_v020_proof(SIDE).unwrap();
        source.advance().unwrap();
        let mut segment = LocalSegment::capture(&source).unwrap();
        assert_eq!(segment.stats().anchor_tick, 1);
        drop(source);
        // Make the segment boundary reachable in one real step, without
        // modifying the existing global limit or its production defaults.
        segment.max_ticks = 1;
        let mut ui = WorldUi::compact();
        let mut hud = Hud::default();
        hud.set_dock_expanded(false);
        let pane = [540, 720];
        let camera = Camera::fit(SIDE, pane);
        let origin = camera.origin(pane);
        let pitch = camera.pitch();
        let x = (32..48)
            .find(|&x| segment.world().cell(x, 32).unwrap().material != EntropyMaterial::Stone)
            .unwrap();
        let point = [
            origin[0] + (f32::from(x) + 0.5) * pitch,
            origin[1] + 32.5 * pitch,
        ];
        let inert = |ui: &mut WorldUi, hud: &mut Hud, owner: &mut LocalSegment, p: [f32; 2]| {
            hud.tap(pane, p[0], p[1]);
            assert_eq!(ui.tap_owned(owner, camera, pane, p).unwrap(), Tap::Consumed);
        };
        let baseline = segment.world().canonical_bytes().unwrap();
        let weather = hud.category_center(pane, Category::Weather).unwrap();
        inert(&mut ui, &mut hud, &mut segment, weather);
        let rain = hud
            .action_center(pane, Action::Power(Power::QuenchHalo))
            .unwrap();
        inert(&mut ui, &mut hud, &mut segment, rain);
        assert!(matches!(
            ui.tap_owned(&mut segment, camera, pane, point),
            Err(JournalError::CommandRejected)
        ));
        assert_eq!(segment.world().canonical_bytes().unwrap(), baseline);
        assert_eq!(segment.stats().actions, 0);

        let land = hud.category_center(pane, Category::Land).unwrap();
        inert(&mut ui, &mut hud, &mut segment, land);
        let stone = Action::Paint(EntropyMaterial::Stone);
        for _ in 0..8 {
            if hud.action_center(pane, stone).is_some() {
                break;
            }
            let next = hud.next_page_center(pane).expect("Land pagination");
            inert(&mut ui, &mut hud, &mut segment, next);
        }
        let paint_button = hud.action_center(pane, stone).expect("Land stone tool");
        inert(&mut ui, &mut hud, &mut segment, paint_button);
        assert_eq!(segment.world().canonical_bytes().unwrap(), baseline);
        assert_eq!(
            ui.tap_owned(&mut segment, camera, pane, point).unwrap(),
            Tap::Action(Receipt::Terrain)
        );
        assert_eq!(
            segment.world().cell(x, 32).unwrap().material,
            EntropyMaterial::Stone
        );
        assert_eq!(segment.stats().actions, 1);

        let inspect = hud.category_center(pane, Category::Inspect).unwrap();
        inert(&mut ui, &mut hud, &mut segment, inspect);
        let step = (400..720)
            .step_by(2)
            .find_map(|y| {
                (6..534).step_by(4).find_map(|x| {
                    let point = [x as f32, y as f32];
                    let mut probe = hud;
                    (probe.tap(pane, point[0], point[1]) == HudHit::Command(HudCommand::Step))
                        .then_some(point)
                })
            })
            .expect("Inspect step button");
        assert_eq!(
            ui.tap_owned(&mut segment, camera, pane, step).unwrap(),
            Tap::Stepped
        );
        assert_eq!(segment.stats().tick, 2);
        let terminal = segment.world().canonical_bytes().unwrap();
        assert_eq!(
            ui.tap_owned(&mut segment, camera, pane, step).unwrap(),
            Tap::ReplayCapped
        );
        assert_eq!(segment.world().canonical_bytes().unwrap(), terminal);
        assert_eq!(
            segment.reopen().unwrap().canonical_bytes().unwrap(),
            terminal
        );
        segment.rollover().unwrap();
        assert_eq!(
            segment.stats(),
            SegmentStats {
                anchor_tick: 2,
                tick: 2,
                actions: 0,
                rollovers: 1
            }
        );
        assert_eq!(segment.world().canonical_bytes().unwrap(), terminal);
        assert_eq!(
            ui.tap_owned(&mut segment, camera, pane, step).unwrap(),
            Tap::Stepped
        );
        assert_eq!(segment.stats().tick, 3);
        assert_eq!(
            segment.reopen().unwrap().canonical_bytes().unwrap(),
            segment.world().canonical_bytes().unwrap()
        );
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

/// Compatibility ID of this deliberately limited private decoder, not an
/// Android schema or a portable backup format.
#[cfg(feature = "private-durable-preview")]
pub const PRIVATE_DURABLE_PROFILE: [u8; 16] = *b"ABX-V020-ALS-001";

/// Detached reader of the baseline frame kinds plus exact default Rain Halo
/// receipts. The caller must authenticate this compatibility ID explicitly.
#[cfg(feature = "private-durable-preview")]
pub const PRIVATE_DURABLE_RAIN_PROFILE: [u8; 16] = *b"ABX-V020-ALS-002";

#[cfg(feature = "private-durable-preview")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DurableSlotDescriptor {
    pub slot: [u8; 16],
    pub profile: [u8; 16],
    pub seed: u64,
    pub side: u16,
    pub preset: Preset,
    pub ruleset: Ruleset,
    pub generation: u32,
    pub anchor_tick: u64,
    pub terminal_tick: u64,
}

#[cfg(feature = "private-durable-preview")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DurableSlotPreview {
    pub descriptor: DurableSlotDescriptor,
    pub suffix_commands: usize,
}

#[cfg(feature = "private-durable-preview")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DurablePreviewError {
    Binding,
    Unauthenticated,
    Rejected,
}

/// Validate an externally authenticated descriptor + exact payload and return
/// metadata only. Caller must authenticate both against an independent private
/// slot; a permissive callback is not authority. No JNI, slot IO, World
/// exposure, generation selection, or adoption. Operate on the owner thread.
#[cfg(feature = "private-durable-preview")]
pub fn preview_authenticated_durable_slot(
    descriptor: DurableSlotDescriptor,
    payload: &[u8],
    authenticate: impl FnOnce(DurableSlotDescriptor, &[u8]) -> bool,
) -> Result<DurableSlotPreview, DurablePreviewError> {
    closed_file_fixture::preview_checked(descriptor, payload, authenticate)
}

// Existing bounded private frame; only the opt-in preview or tests can
// decode it. File generation, export, and mutation are test-only.
mod closed_file_fixture {
    use super::super::{decode_entry, encode_entry, PRESETS, RECORD};
    use super::*;
    use crate::checkpoint_sections::MAX_ENVELOPE_BYTES;
    #[cfg(test)]
    use eidolith::entropy::EntropyMaterial;
    use eidolith::nexus::crc32_ieee;
    #[cfg(test)]
    use std::{
        fs,
        io::{Read, Write},
        path::{Path, PathBuf},
    };

    const HEADER: usize = 43;
    const PAINT_ROW: usize = RECORD + 1;
    const ACTOR_ROW: usize = RECORD + 9;
    const CRC: usize = 4;
    const MAX_FILE: usize = HEADER + MAX_ENVELOPE_BYTES + MAX_SEGMENT_COMMANDS * ACTOR_ROW + CRC;

    // Anchor-payment witness is deliberately NOT recovered from this frame.
    // Current closed-file fixture is expressly limited to no paid workshops
    // and terrain paint/standard wildlife spawn; the named Rain profile
    // adds the exactly qualified default Rain Halo receipt.
    #[derive(Clone, Copy)]
    struct Expected {
        side: u16,
        ruleset: Ruleset,
        seed: u64,
        preset: Preset,
        generation: u32,
    }

    // Used by tests and to verify a recovered frame byte-for-byte; no public writer.
    fn fixture_frame(local: &LocalSegment) -> Result<Vec<u8>, SegmentError> {
        local.ensure_live()?;
        if !local.anchor.paid.is_empty()
            || !local.current.craft_receipts().is_empty()
            || local.anchor.bytes.len() > MAX_ENVELOPE_BYTES
            || local.entries.len() > MAX_SEGMENT_COMMANDS
        {
            return Err(SegmentError::Limit);
        }
        let preset = PRESETS
            .iter()
            .position(|p| *p == local.anchor.preset)
            .ok_or(SegmentError::Binding)? as u8;
        let spawn = local
            .entries
            .iter()
            .any(|r| matches!(r.entry.command, Command::Spawn { .. }));
        let rain = local.anchor.ruleset == Ruleset::V020
            && local
                .entries
                .iter()
                .any(|r| LocalSegment::is_default_rain(r.entry.command));
        // This new receipt form is a disposable qualification fixture.
        // Neither feature-gated detached compatibility profile authorizes it.
        let awakening = cfg!(test)
            && local.anchor.ruleset == Ruleset::V020
            && local
                .entries
                .iter()
                .any(|r| matches!(r.entry.command, Command::AwakenGrove { .. }));
        if awakening && rain {
            return Err(SegmentError::Binding);
        }
        let has_receipt_data = spawn || rain || awakening;
        let row_size = if has_receipt_data {
            ACTOR_ROW
        } else {
            PAINT_ROW
        };
        let mut f = Vec::with_capacity(
            HEADER + local.anchor.bytes.len() + row_size * local.entries.len() + CRC,
        );
        f.extend_from_slice(if awakening {
            b"ALS3"
        } else if rain {
            b"ALS2"
        } else if spawn {
            b"ALS1"
        } else {
            b"ALS0"
        });
        f.extend_from_slice(&local.anchor.binding.side.to_le_bytes());
        f.extend_from_slice(&local.anchor.binding.seed.to_le_bytes());
        f.push(preset);
        f.extend_from_slice(&local.anchor.binding.tick.to_le_bytes());
        f.extend_from_slice(&local.terminal_tick.to_le_bytes());
        f.extend_from_slice(&local.rollovers.to_le_bytes());
        f.extend_from_slice(&(local.anchor.bytes.len() as u32).to_le_bytes());
        f.extend_from_slice(&(local.entries.len() as u32).to_le_bytes());
        f.extend_from_slice(&local.anchor.bytes);
        for row in &local.entries {
            let (tag, id) = match (row.entry.command, row.receipt) {
                (
                    Command::Terrain {
                        tool: crate::Tool::Paint(_),
                        ..
                    },
                    Receipt::Terrain,
                ) => (1, 0),
                (Command::Spawn { .. }, Receipt::Spawn(id)) if id != 0 => (2, id),
                (cmd, Receipt::Power(r))
                    if rain
                        && LocalSegment::is_default_rain(cmd)
                        && !r.blocked
                        && (1..=13).contains(&r.changed) =>
                {
                    (3, u64::from(r.changed))
                }
                (
                    Command::AwakenGrove { id, .. },
                    Receipt::GroveAwakened {
                        id: actual,
                        vegetation_spent,
                    },
                ) if awakening
                    && actual == id
                    && vegetation_spent == crate::field_specimens::AWAKEN_VEGETATION_COST =>
                {
                    (4, id)
                }
                _ => return Err(SegmentError::Binding),
            };
            f.extend_from_slice(&encode_entry(row.entry));
            f.push(tag);
            if has_receipt_data {
                f.extend_from_slice(&id.to_le_bytes());
            }
        }
        f.extend_from_slice(&crc32_ieee(&f).to_le_bytes());
        Ok(f)
    }

    #[cfg(test)]
    fn recover_frame(bytes: &[u8], expected: Expected) -> Result<LocalSegment, SegmentError> {
        recover_frame_for_profile(bytes, expected, false, false)
    }

    fn recover_frame_for_profile(
        bytes: &[u8],
        expected: Expected,
        allow_default_rain: bool,
        allow_awakening_fixture: bool,
    ) -> Result<LocalSegment, SegmentError> {
        recover_frame_with_active_gate(bytes, expected, allow_default_rain, allow_awakening_fixture, false)
    }

    fn recover_frame_with_active_gate(
        bytes: &[u8],
        expected: Expected,
        allow_default_rain: bool,
        allow_awakening_fixture: bool,
        active_calamity_test: bool,
    ) -> Result<LocalSegment, SegmentError> {
        let bad = || SegmentError::Binding;
        if !(HEADER + CRC..=MAX_FILE).contains(&bytes.len()) {
            return Err(bad());
        }
        let row_size = match &bytes[..4] {
            b"ALS0" => PAINT_ROW,
            b"ALS1" => ACTOR_ROW,
            b"ALS2" if allow_default_rain && expected.ruleset == Ruleset::V020 => ACTOR_ROW,
            b"ALS3"
                if cfg!(test) && allow_awakening_fixture && expected.ruleset == Ruleset::V020 =>
            {
                ACTOR_ROW
            }
            _ => return Err(bad()),
        };
        let end = bytes.len() - CRC;
        let u32_at = |i| {
            let v: [u8; 4] = bytes[i..i + 4].try_into().expect("bounded header");
            u32::from_le_bytes(v)
        };
        let u64_at = |i| {
            let v: [u8; 8] = bytes[i..i + 8].try_into().expect("bounded header");
            u64::from_le_bytes(v)
        };
        if crc32_ieee(&bytes[..end]) != u32_at(end) {
            return Err(bad());
        }
        let side = u16::from_le_bytes([bytes[4], bytes[5]]);
        let seed = u64_at(6);
        let preset = *PRESETS.get(usize::from(bytes[14])).ok_or_else(bad)?;
        let tick = u64_at(15);
        let terminal_tick = u64_at(23);
        let rollovers = u32_at(31);
        let anchor_len = u32_at(35) as usize;
        let count = u32_at(39) as usize;
        if side != expected.side
            || !matches!(
                (side, expected.ruleset),
                (256, Ruleset::V010) | (128, Ruleset::V020)
            )
            || seed != expected.seed
            || preset != expected.preset
            || rollovers != expected.generation
        {
            return Err(bad());
        }
        if tick > terminal_tick
            || terminal_tick > MAX_CURSOR_TICK
            || terminal_tick - tick > MAX_SEGMENT_TICKS
            || anchor_len > MAX_ENVELOPE_BYTES
            || count > MAX_SEGMENT_COMMANDS
            || HEADER + anchor_len + count * row_size != end
        {
            return Err(SegmentError::Limit);
        }
        let mut entries = Vec::with_capacity(count);
        let mut prior = tick;
        for row in bytes[HEADER + anchor_len..end].chunks_exact(row_size) {
            let entry = decode_entry(&row[..RECORD]).map_err(SegmentError::Command)?;
            let id = if row_size == ACTOR_ROW {
                u64::from_le_bytes(row[RECORD + 1..].try_into().expect("fixed fixture row"))
            } else {
                0
            };
            let receipt = match (entry.command, row[RECORD], id) {
                (
                    Command::Terrain {
                        tool: crate::Tool::Paint(_),
                        ..
                    },
                    1,
                    0,
                ) => Receipt::Terrain,
                (Command::Spawn { .. }, 2, id) if id != 0 => Receipt::Spawn(id),
                (cmd, 3, id)
                    if allow_default_rain
                        && &bytes[..4] == b"ALS2"
                        && LocalSegment::is_default_rain(cmd)
                        && (1..=13).contains(&id) =>
                {
                    Receipt::Power(crate::powers::PowerReceipt {
                        changed: id as u16,
                        blocked: false,
                    })
                }
                (
                    Command::AwakenGrove {
                        id: expected_id, ..
                    },
                    4,
                    id,
                ) if cfg!(test)
                    && allow_awakening_fixture
                    && &bytes[..4] == b"ALS3"
                    && expected_id == id =>
                {
                    Receipt::GroveAwakened {
                        id,
                        vegetation_spent: crate::field_specimens::AWAKEN_VEGETATION_COST,
                    }
                }
                _ => return Err(bad()),
            };
            if entry.tick < prior
                || entry.tick > terminal_tick
                || row[..RECORD] != encode_entry(entry)
            {
                return Err(bad());
            }
            check_command(entry.command, side).map_err(SegmentError::Command)?;
            prior = entry.tick;
            entries.push(Logged { entry, receipt });
        }
        let anchor = Anchor {
            binding: Binding { seed, side, tick },
            preset,
            ruleset: expected.ruleset,
            active_calamity_test,
            bytes: bytes[HEADER..HEADER + anchor_len].to_vec(),
            paid: Vec::new(),
        };
        let mut current = anchor.reopen()?;
        for row in &entries {
            replay_to(&mut current, row.entry.tick)?;
            if apply(&mut current, row.entry).map_err(SegmentError::Command)? != row.receipt {
                return Err(SegmentError::ReplayDiverged);
            }
        }
        replay_to(&mut current, terminal_tick)?;
        let value = LocalSegment {
            anchor,
            current,
            terminal_tick,
            entries,
            rollovers,
            failed: false,
            #[cfg(test)]
            max_ticks: MAX_SEGMENT_TICKS,
            #[cfg(test)]
            max_commands: MAX_SEGMENT_COMMANDS,
        };
        if fixture_frame(&value)? != bytes {
            return Err(bad());
        }
        Ok(value)
    }

    #[cfg(feature = "private-durable-preview")]
    pub(super) fn preview_checked(
        descriptor: DurableSlotDescriptor,
        bytes: &[u8],
        authenticate: impl FnOnce(DurableSlotDescriptor, &[u8]) -> bool,
    ) -> Result<DurableSlotPreview, DurablePreviewError> {
        use DurablePreviewError::*;
        let allow_default_rain = match descriptor.profile {
            PRIVATE_DURABLE_PROFILE => false,
            PRIVATE_DURABLE_RAIN_PROFILE => true,
            _ => return Err(Binding),
        };
        if !(HEADER + CRC..=MAX_FILE).contains(&bytes.len())
            || descriptor.side != 128
            || descriptor.ruleset != Ruleset::V020
            || descriptor.slot[6] >> 4 != 4
            || descriptor.slot[8] >> 6 != 2
            || descriptor.anchor_tick > descriptor.terminal_tick
            || descriptor.terminal_tick > MAX_CURSOR_TICK
            || descriptor.terminal_tick - descriptor.anchor_tick > MAX_SEGMENT_TICKS
        {
            return Err(Binding);
        }
        if !authenticate(descriptor, bytes) {
            return Err(Unauthenticated);
        }
        let expected = Expected {
            side: descriptor.side,
            ruleset: descriptor.ruleset,
            seed: descriptor.seed,
            preset: descriptor.preset,
            generation: descriptor.generation,
        };
        let recovered = recover_frame_for_profile(bytes, expected, allow_default_rain, false)
            .map_err(|_| Rejected)?;
        let stats = recovered.stats();
        if (stats.anchor_tick, stats.tick, stats.rollovers)
            != (
                descriptor.anchor_tick,
                descriptor.terminal_tick,
                descriptor.generation,
            )
        {
            return Err(Binding);
        }
        // Native replay can autonomously produce an unsupported owner
        // after the anchor. Refuse that terminal state too; never return it.
        capture_anchor_bytes(recovered.world(), false).map_err(|_| Rejected)?;
        Ok(DurableSlotPreview {
            descriptor,
            suffix_commands: stats.actions,
        })
    }

    #[cfg(test)]
    struct Scratch(PathBuf);
    #[cfg(test)]
    impl Scratch {
        fn new() -> Self {
            static SEQ: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let root = std::env::temp_dir();
            loop {
                let tag = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let path = root.join(format!(
                    "aether-private-segment-{}-{tag}",
                    std::process::id()
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(e) => panic!("isolated temporary fixture: {e}"),
                }
            }
        }
    }
    #[cfg(test)]
    impl Drop for Scratch {
        fn drop(&mut self) {
            // The helper only wrote these three fixed private fixture files.
            for name in ["zero", "one", "two"] {
                let _ = fs::remove_file(self.0.join(name));
            }
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[cfg(test)]
    fn closed_file(path: &Path, bytes: &[u8]) {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .unwrap();
        f.write_all(bytes).unwrap();
        f.sync_all().unwrap();
    }

    #[cfg(test)]
    fn read_closed(path: &Path, expected: Expected) -> Result<LocalSegment, SegmentError> {
        recover_frame(&read_closed_bytes(path)?, expected)
    }

    #[cfg(test)]
    fn read_closed_bytes(path: &Path) -> Result<Vec<u8>, SegmentError> {
        let file = fs::File::open(path).map_err(|_| SegmentError::Binding)?;
        let mut bytes = Vec::new();
        file.take(MAX_FILE as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| SegmentError::Binding)?;
        Ok(bytes)
    }

    #[test]
    fn closed_post_rollover_spawn_awakens_once_and_cold_continues_without_losing_older_file() {
        use crate::{
            bestiary::BiomeProfile::TemperateCanopy,
            calamity_tape::CalamityTape,
            field_specimens::{FieldMotion, AWAKEN_VEGETATION_COST},
            journal::Journal,
            specimen_studio::CatalogEntry,
        };
        use eidolith_ethelia::{
            blueprint::DevelopmentalStage::{Dormant, MatureAdult},
            taxonomy::{BodyPlan, KingdomId},
        };
        const SEED: u64 = 4507;
        const SIDE: u16 = 128;
        let expected = Expected {
            side: SIDE,
            ruleset: Ruleset::V020,
            seed: SEED,
            preset: Preset::BoxWorld,
            generation: 0,
        };
        let new = || {
            let mut w =
                World::new_with_ruleset(SEED, expected.preset, SIDE, expected.ruleset).unwrap();
            w.calamities = CalamityTape::new_v020_proof(SIDE).unwrap();
            w
        };
        let mut owner = new();
        let mut probe = new();
        for _ in 0..9 {
            probe.advance().unwrap();
        }
        let (x, y) = (8..SIDE - 8)
            .flat_map(|y| (8..SIDE - 8).map(move |x| (x, y)))
            .find(|&(x, y)| {
                owner.cell(x, y).is_some_and(|c| TemperateCanopy.admits(c))
                    && probe.cell(x, y).is_some_and(|c| {
                        c.ice_mu == 0
                            && c.vegetation_mu >= 180 + AWAKEN_VEGETATION_COST
                            && TemperateCanopy.admits(c)
                    })
            })
            .expect("generated realm has a real funded canopy");
        drop(probe);
        let mut abj =
            Journal::new_with_ruleset(SEED, expected.preset, SIDE, expected.ruleset).unwrap();
        let entry = CatalogEntry {
            kingdom: KingdomId::VerdantWoodlands,
            plan: BodyPlan::BotanicalAmbulatory,
        };
        let Receipt::SpecimenDeployed(id) = abj
            .commit(
                &mut owner,
                Command::DeploySpecimen {
                    x,
                    y,
                    entry,
                    stage: Dormant,
                    design: 97,
                },
            )
            .unwrap()
        else {
            panic!("actual ETHELIA deployment")
        };
        for _ in 0..8 {
            abj.advance(&mut owner).unwrap();
        }
        let mut hot = LocalSegment::capture(&owner).unwrap();
        drop(owner);
        hot.advance().unwrap();
        let files = Scratch::new();
        let zero = files.0.join("zero");
        let one = files.0.join("one");
        let two = files.0.join("two");
        let old = fixture_frame(&hot).unwrap();
        closed_file(&zero, &old);
        hot.rollover().unwrap();
        let gen1 = Expected {
            generation: 1,
            ..expected
        };
        let initial = fixture_frame(&hot).unwrap();
        closed_file(&one, &initial);
        let mut hot = read_closed(&one, gen1).unwrap();
        let before = hot.world().cell(x, y).unwrap();
        let source = hot.world().field().unwrap().get(id).unwrap().clone();
        assert_eq!(
            (source.motion(), source.tile(), source.age_ticks()),
            (FieldMotion::Rooted, (x, y), 9)
        );
        assert_eq!(source.organism().blueprint.stage, Dormant);
        let denied = hot.world().canonical_bytes().unwrap();
        assert!(hot
            .commit(Command::AwakenGrove { id, x: x + 1, y })
            .is_err());
        assert_eq!(hot.world().canonical_bytes().unwrap(), denied);
        assert_eq!(hot.stats().actions, 0);

        let cmd = Command::AwakenGrove { id, x, y };
        let receipt = Receipt::GroveAwakened {
            id,
            vegetation_spent: AWAKEN_VEGETATION_COST,
        };
        assert_eq!(hot.commit(cmd).unwrap(), receipt);
        let once = hot.world().canonical_bytes().unwrap();
        assert!(hot.commit(cmd).is_err());
        assert_eq!(hot.world().canonical_bytes().unwrap(), once);
        assert_eq!(hot.stats().actions, 1);
        let check = |realm: &LocalSegment| {
            let actor = realm.world().field().unwrap().get(id).unwrap();
            assert_eq!(actor.id(), source.id());
            assert_eq!(actor.tile(), source.tile());
            assert_eq!(actor.age_ticks(), source.age_ticks());
            assert_eq!(actor.health(), source.health());
            assert_eq!(actor.motion(), FieldMotion::Ground);
            assert_eq!(actor.organism().blueprint.stage, MatureAdult);
            let mut same = actor.organism().blueprint.clone();
            same.stage = Dormant;
            assert_eq!(&same.to_compact_bytes(), source.card());
            let mut paid = before;
            paid.vegetation_mu -= AWAKEN_VEGETATION_COST;
            assert_eq!(realm.world().cell(x, y), Some(paid));
        };
        check(&hot);
        let suffix = fixture_frame(&hot).unwrap();
        assert_eq!(&suffix[..4], b"ALS3");
        closed_file(&two, &suffix);
        let saved = read_closed_bytes(&two).unwrap();
        // Both grandfathered profile gate combinations reject ALS3.
        assert!(recover_frame_for_profile(&saved, gen1, false, false).is_err());
        assert!(recover_frame_for_profile(&saved, gen1, true, false).is_err());
        let mut cold = recover_frame_for_profile(&saved, gen1, false, true).unwrap();
        check(&cold);
        assert_eq!(cold.world().canonical_bytes().unwrap(), once);
        assert_eq!(fixture_frame(&cold).unwrap(), suffix);

        cold.rollover().unwrap();
        let gen2 = Expected {
            generation: 2,
            ..expected
        };
        let paid_anchor = fixture_frame(&cold).unwrap();
        assert_eq!(&paid_anchor[..4], b"ALS0");
        let later = Scratch::new();
        let good = later.0.join("zero");
        let torn = later.0.join("one");
        closed_file(&good, &paid_anchor);
        // Model a truncated latest candidate without replacing any generation.
        closed_file(&torn, &paid_anchor[..paid_anchor.len() - 2]);
        assert!(read_closed(&torn, gen2).is_err());
        let mut resumed = read_closed(&torn, gen2)
            .or_else(|_| read_closed(&good, gen2))
            .unwrap();
        check(&resumed);
        assert_eq!(resumed.stats().actions, 0);
        assert_eq!(resumed.world().canonical_bytes().unwrap(), once);
        assert_eq!(read_closed_bytes(&zero).unwrap(), old);
        assert_eq!(read_closed_bytes(&one).unwrap(), initial);
        assert_eq!(read_closed_bytes(&two).unwrap(), suffix);
        for _ in 0..3 {
            hot.advance().unwrap();
            cold.advance().unwrap();
            resumed.advance().unwrap();
            let next = hot.world().canonical_bytes().unwrap();
            assert_eq!(cold.world().canonical_bytes().unwrap(), next);
            assert_eq!(resumed.world().canonical_bytes().unwrap(), next);
        }
    }

    #[test]
    fn active_cal2_flintskitter_rollover_keeps_real_drive_burst_and_cold_progress() {
        use crate::{
            calamities::CalamityKind,
            calamity_tape::CalamityTape,
            journal::Journal,
            staged_world_checkpoint::capture_modern_world_for_test,
        };
        const SIDE: u16 = 128;
        const SEED: u64 = 4507;
        let preset = Preset::BoxWorld;
        let ruleset = Ruleset::V020;
        let mut live = World::new_with_ruleset(SEED, preset, SIDE, ruleset).unwrap();
        let mut ordinary = World::new_with_ruleset(SEED, preset, SIDE, ruleset).unwrap();
        assert_eq!(live.civilizations().workers().len(), 0);
        live.calamities = CalamityTape::new_v020_proof(SIDE).unwrap();
        let j = || Journal::new_with_ruleset(SEED, preset, SIDE, ruleset).unwrap();
        let mut journal = j();
        let mut ordinary_journal = j();
        let (x,y) = (24..74)
            .flat_map(|y| (24..74).map(move |x| (x,y)))
            .find(|&(x,y)| (x..x+4).all(|xx| live.cell(xx,y).is_some_and(|c| {
                c.material.is_solid() && !matches!(c.material, EntropyMaterial::Bedrock | EntropyMaterial::FirebreakStone)
                    && c.water_mu == 0 && c.lava_mu == 0 && !c.burning
            }))).expect("true open native corridor for Flintskitter");
        let summon = Command::Summon {kind: CalamityKind::Flintskitter,x,y};
        let Receipt::Summoned(boss) = journal.commit(&mut live,summon).unwrap()
            else {panic!("native Flintskitter did not enter the realm")};
        assert_eq!(ordinary_journal.commit(&mut ordinary,summon).unwrap(), Receipt::Summoned(boss));
        let drive = Command::DriveCalamity {id: boss, dx: 1, dy: 0};
        let burst = Command::CalamityBurst {id: boss, dx: 1, dy: 0};
        for (command, receipt) in [(drive, Receipt::Driven), (burst, Receipt::CalamityBurst(3))] {
            assert_eq!(journal.commit(&mut live,command).unwrap(),receipt);
            assert_eq!(ordinary_journal.commit(&mut ordinary,command).unwrap(),receipt);
        }
        assert!(matches!(LocalSegment::capture(&live), Err(SegmentError::Binding)));
        assert!(matches!(
            LocalSegment::capture_with_active_gate(&ordinary, true),
            Err(SegmentError::Capture(StagedWorldError::Calamity(_)))
        ));
        drop(ordinary);

        let files = Scratch::new();
        let zero = files.0.join("zero");
        let one = files.0.join("one");
        let two = files.0.join("two");
        let expect = Expected {side:SIDE,ruleset,seed:SEED,preset,generation:0};
        let mut hot = LocalSegment::capture_with_active_gate(&live,true).unwrap();
        assert_eq!(live.calamities().projectiles().len(), 3);
        let original = fixture_frame(&hot).unwrap();
        closed_file(&zero, &original);
        // Neither prior closed-file scope gets a broader permission merely
        // because an otherwise well-formed ALS0 embeds an active ACS anchor.
        assert!(recover_frame_for_profile(&original,expect,false,false).is_err());
        assert!(recover_frame_for_profile(&original,expect,true,false).is_err());

        hot.advance().unwrap();
        journal.advance(&mut live).unwrap();
        assert_eq!(hot.world().canonical_bytes().unwrap(),live.canonical_bytes().unwrap());
        assert!(!live.calamities().projectiles().is_empty());
        hot.rollover().unwrap();
        let gen1 = Expected {generation:1, ..expect};
        let replacement = fixture_frame(&hot).unwrap();
        closed_file(&one,&replacement);
        closed_file(&two,&replacement[..replacement.len()-2]);
        let open = |p: &Path| {
            recover_frame_with_active_gate(&read_closed_bytes(p)?,gen1,false,false,true)
        };
        assert!(open(&two).is_err());
        let mut cold = open(&two).or_else(|_|open(&one)).unwrap();
        assert_eq!(read_closed_bytes(&zero).unwrap(), original);
        assert_eq!(read_closed_bytes(&one).unwrap(), replacement);
        assert_eq!(fixture_frame(&cold).unwrap(), replacement);
        let same = |realm: &World, owner: &World| {
            let a = &realm.calamities().encounters()[0];
            let b = &owner.calamities().encounters()[0];
            assert_eq!(a.boss.id,boss);
            assert_eq!((a.boss.x,a.boss.y,a.drive_intent(),a.last_burst()),
                       (b.boss.x,b.boss.y,b.drive_intent(),b.last_burst()));
            assert_eq!(realm.calamities().projectiles(),owner.calamities().projectiles());
            assert_eq!(realm.canonical_bytes().unwrap(),owner.canonical_bytes().unwrap());
            assert_eq!(capture_modern_world_for_test(realm).unwrap(),capture_modern_world_for_test(owner).unwrap());
        };
        same(cold.world(),&live);
        assert_eq!(cold.world().calamities().encounters()[0].last_burst(),Some(0));
        assert!(cold.world().calamities().encounters()[0].drive_intent().is_some());
        for _ in 0..3 {
            cold.advance().unwrap();
            journal.advance(&mut live).unwrap();
            same(cold.world(),&live);
        }
    }

    #[cfg(feature = "private-durable-preview")]
    #[test]
    fn private_durable_preview_requires_auth_descriptor_and_exact_native_recovery() {
        use crate::calamity_tape::CalamityTape;
        let preset = Preset::BoxWorld;
        let mut owner = World::new_with_ruleset(4507, preset, 128, Ruleset::V020).unwrap();
        owner.calamities = CalamityTape::new_v020_proof(128).unwrap();
        owner.advance().unwrap();
        let mut rolling = LocalSegment::capture(&owner).unwrap();
        rolling.advance().unwrap();
        rolling
            .commit(Command::Terrain {
                x: 127,
                y: 127,
                tool: crate::Tool::Paint(EntropyMaterial::Stone),
            })
            .unwrap();
        let bytes = fixture_frame(&rolling).unwrap();
        let mut slot = [0u8; 16];
        slot[6] = 0x40;
        slot[8] = 0x80;
        let d = DurableSlotDescriptor {
            slot,
            profile: PRIVATE_DURABLE_PROFILE,
            seed: 4507,
            side: 128,
            preset,
            ruleset: Ruleset::V020,
            generation: 0,
            anchor_tick: 1,
            terminal_tick: 2,
        };
        let authenticate = |desc, candidate: &[u8]| desc == d && candidate == bytes.as_slice();
        assert_eq!(
            preview_authenticated_durable_slot(d, &bytes, authenticate),
            Ok(DurableSlotPreview {
                descriptor: d,
                suffix_commands: 1
            })
        );
        assert_eq!(
            preview_authenticated_durable_slot(d, &bytes, |_, _| false),
            Err(DurablePreviewError::Unauthenticated)
        );
        assert_eq!(
            preview_authenticated_durable_slot(
                DurableSlotDescriptor {
                    terminal_tick: 3,
                    ..d
                },
                &bytes,
                |_, _| true
            ),
            Err(DurablePreviewError::Binding)
        );
        assert_eq!(
            preview_authenticated_durable_slot(
                DurableSlotDescriptor { generation: 1, ..d },
                &bytes,
                |_, _| true
            ),
            Err(DurablePreviewError::Rejected)
        );
        assert_eq!(
            preview_authenticated_durable_slot(
                DurableSlotDescriptor {
                    profile: [0; 16],
                    ..d
                },
                &bytes,
                |_, _| panic!("wrong profile passed auth")
            ),
            Err(DurablePreviewError::Binding)
        );
        let mut foreign_slot = slot;
        foreign_slot[0] ^= 1;
        assert_eq!(
            preview_authenticated_durable_slot(
                DurableSlotDescriptor {
                    slot: foreign_slot,
                    ..d
                },
                &bytes,
                authenticate
            ),
            Err(DurablePreviewError::Unauthenticated)
        );
        let mut malformed = bytes.clone();
        let at = malformed.len() - CRC - 1;
        malformed[at] = 255;
        let crc_at = malformed.len() - CRC;
        let repaired = crc32_ieee(&malformed[..crc_at]);
        malformed[crc_at..].copy_from_slice(&repaired.to_le_bytes());
        assert_eq!(
            preview_authenticated_durable_slot(d, &malformed, |_, _| true),
            Err(DurablePreviewError::Rejected)
        );
        assert_eq!(owner.tick(), 1);
    }

    #[cfg(feature = "private-durable-preview")]
    #[test]
    fn rain_profile_closed_suffix_auth_and_wet_ground_continuation() {
        use crate::{
            calamity_tape::CalamityTape,
            hud::{Action, Category, Hud},
            powers::Power,
            presentation::{Tap, WorldUi},
            view::Camera,
        };
        let mut world =
            World::new_with_ruleset(4507, Preset::BoxWorld, 128, Ruleset::V020).unwrap();
        world.calamities = CalamityTape::new_v020_proof(128).unwrap();
        world.advance().unwrap();
        let mut hot = LocalSegment::capture(&world).unwrap();
        drop(world);
        let mut ui = WorldUi::compact();
        let mut hud = Hud::default();
        hud.set_dock_expanded(false);
        let pane = [540, 720];
        let camera = Camera::fit(128, pane);
        let origin = camera.origin(pane);
        let pitch = camera.pitch();
        let x = (24..56)
            .find(|&x| hot.world().cell(x, 32).unwrap().water_mu == 0)
            .unwrap();
        let target = [
            origin[0] + (f32::from(x) + 0.5) * pitch,
            origin[1] + 32.5 * pitch,
        ];
        let before = hot.world().cell(x, 32).unwrap();
        let unrelated = hot.world().cell(90, 32).unwrap();
        let select = |ui: &mut WorldUi, hot: &mut LocalSegment, p| {
            assert_eq!(ui.tap_owned(hot, camera, pane, p).unwrap(), Tap::Consumed);
        };
        let weather = hud.category_center(pane, Category::Weather).unwrap();
        hud.tap(pane, weather[0], weather[1]);
        select(&mut ui, &mut hot, weather);
        select(
            &mut ui,
            &mut hot,
            hud.action_center(pane, Action::Power(Power::RainHalo))
                .unwrap(),
        );
        let Tap::Action(Receipt::Power(receipt)) =
            ui.tap_owned(&mut hot, camera, pane, target).unwrap()
        else {
            panic!("actual native Rain Halo receipt");
        };
        assert!((1..=13).contains(&receipt.changed) && !receipt.blocked);
        let wet = hot.world().cell(x, 32).unwrap();
        assert!(wet.water_mu > before.water_mu);
        assert_eq!(
            (wet.material, wet.elevation_cm),
            (before.material, before.elevation_cm)
        );
        assert_eq!(hot.world().cell(90, 32), Some(unrelated));
        let invariant = hot.world().canonical_bytes().unwrap();
        select(
            &mut ui,
            &mut hot,
            hud.action_center(pane, Action::Power(Power::QuenchHalo))
                .unwrap(),
        );
        assert!(matches!(
            ui.tap_owned(&mut hot, camera, pane, target),
            Err(JournalError::CommandRejected)
        ));
        assert_eq!(hot.world().canonical_bytes().unwrap(), invariant);
        assert_eq!(hot.stats().actions, 1);

        let expected = Expected {
            side: 128,
            ruleset: Ruleset::V020,
            seed: 4507,
            preset: Preset::BoxWorld,
            generation: 0,
        };
        let descriptor = DurableSlotDescriptor {
            slot: [0, 0, 0, 0, 0, 0, 0x40, 0, 0x80, 0, 0, 0, 0, 0, 0, 1],
            profile: PRIVATE_DURABLE_RAIN_PROFILE,
            seed: expected.seed,
            side: expected.side,
            preset: expected.preset,
            ruleset: expected.ruleset,
            generation: 0,
            anchor_tick: 1,
            terminal_tick: 1,
        };
        let bytes = fixture_frame(&hot).unwrap();
        assert_eq!(&bytes[..4], b"ALS2");
        let prior_profile = DurableSlotDescriptor {
            profile: PRIVATE_DURABLE_PROFILE,
            ..descriptor
        };
        assert_eq!(
            preview_authenticated_durable_slot(prior_profile, &bytes, |d, b| {
                d == prior_profile && b == bytes.as_slice()
            }),
            Err(DurablePreviewError::Rejected)
        );
        assert_eq!(
            preview_authenticated_durable_slot(descriptor, &bytes, |d, b| {
                d == prior_profile && b == bytes.as_slice()
            }),
            Err(DurablePreviewError::Unauthenticated)
        );
        assert_eq!(
            preview_authenticated_durable_slot(descriptor, &bytes, |d, candidate| d == descriptor
                && candidate == bytes.as_slice()),
            Ok(DurableSlotPreview {
                descriptor,
                suffix_commands: 1
            })
        );
        let mut wrong_receipt = bytes.clone();
        let receipt_at = wrong_receipt.len() - CRC - 8;
        wrong_receipt[receipt_at] = if receipt.changed == 1 { 2 } else { 1 };
        let crc_at = wrong_receipt.len() - CRC;
        let crc = crc32_ieee(&wrong_receipt[..crc_at]);
        wrong_receipt[crc_at..].copy_from_slice(&crc.to_le_bytes());
        assert_eq!(
            preview_authenticated_durable_slot(descriptor, &wrong_receipt, |_, _| true),
            Err(DurablePreviewError::Rejected)
        );
        let mut cold = recover_frame_for_profile(&bytes, expected, true, false).unwrap();
        assert_eq!(cold.world().cell(x, 32), Some(wet));
        assert_eq!(cold.world().canonical_bytes().unwrap(), invariant);
        for _ in 0..3 {
            hot.advance().unwrap();
            cold.advance().unwrap();
            assert_eq!(
                cold.world().canonical_bytes().unwrap(),
                hot.world().canonical_bytes().unwrap()
            );
        }
        cold.rollover().unwrap();
        let anchor = fixture_frame(&cold).unwrap();
        assert_eq!(&anchor[..4], b"ALS0");
        let rolled_descriptor = DurableSlotDescriptor {
            generation: 1,
            anchor_tick: 4,
            terminal_tick: 4,
            ..descriptor
        };
        assert_eq!(
            preview_authenticated_durable_slot(rolled_descriptor, &anchor, |d, b| {
                d == rolled_descriptor && b == anchor.as_slice()
            }),
            Ok(DurableSlotPreview {
                descriptor: rolled_descriptor,
                suffix_commands: 0
            })
        );
        let mut rolled = recover_frame(
            &anchor,
            Expected {
                generation: 1,
                ..expected
            },
        )
        .unwrap();
        rolled.advance().unwrap();
        hot.advance().unwrap();
        assert_eq!(
            rolled.world().canonical_bytes().unwrap(),
            hot.world().canonical_bytes().unwrap()
        );
    }

    #[test]
    #[ignore = "test-only child stdin verifier for the JVM A/B pair probe"]
    fn native_als_checkpoint_witness() {
        let generation = match std::env::var("AETHER_M6_NATIVE_WITNESS").as_deref() {
            Ok("0") => 0,
            Ok("1") => 1,
            _ => panic!("native witness requires an independently staged generation"),
        };
        let expected = Expected {
            side: 128,
            ruleset: Ruleset::V020,
            seed: 4507,
            preset: Preset::BoxWorld,
            generation,
        };
        let mut bytes = Vec::new();
        std::io::stdin()
            .lock()
            .take(MAX_FILE as u64 + 1)
            .read_to_end(&mut bytes)
            .unwrap();
        let owner = recover_frame(&bytes, expected).expect("native bounded ALS reopen refused");
        assert_eq!(
            owner.stats().tick,
            if generation == 0 { 4099 } else { 4102 }
        );
        assert_eq!(
            owner.world().cell(127, 127).unwrap().material,
            EntropyMaterial::Stone
        );
        assert_eq!(fixture_frame(&owner).unwrap(), bytes);
        // Java also requires the successful exit; a stale binary/filter
        // running zero tests can never issue this exact acceptance marker.
        println!("\nAETHER_M6_NATIVE_ACCEPTED_{generation}");
    }

    #[cfg(feature = "private-durable-preview")]
    #[test]
    #[ignore = "detached child for the actual Java DurableCheckpointPair listing probe"]
    fn authenticated_slot_listing_witness() {
        // The JVM owns its test key and sends these bytes only after its
        // production-shaped pair verifies the mac/binding. This process
        // interface is test-only, not an Android authentication endpoint.
        let (generation, anchor_tick, terminal_tick) =
            match std::env::var("AETHER_M6_LIST_GENERATION").as_deref() {
                Ok("0") => (0, 4096, 4099),
                Ok("1") => (1, 4099, 4102),
                _ => panic!("no independently staged generation"),
            };
        let slot: [u8; 16] = [
            0x3d, 0x64, 0x28, 0x09, 0x12, 0xfd, 0x4c, 0x7a, 0xa9, 0xe4, 0x00, 0x2c, 0x11, 0xd2,
            0x10, 0xc0,
        ];
        let expected = DurableSlotDescriptor {
            slot,
            profile: PRIVATE_DURABLE_PROFILE,
            seed: 4507,
            side: 128,
            preset: Preset::BoxWorld,
            ruleset: Ruleset::V020,
            generation,
            anchor_tick,
            terminal_tick,
        };
        let mut input = std::io::stdin().lock();
        let mut descriptor_bytes = [0u8; 32];
        input.read_exact(&mut descriptor_bytes).unwrap();
        let mut bytes = Vec::new();
        input
            .take(MAX_FILE as u64 + 1)
            .read_to_end(&mut bytes)
            .unwrap();
        let slot: [u8; 16] = descriptor_bytes[..16].try_into().unwrap();
        let profile: [u8; 16] = descriptor_bytes[16..].try_into().unwrap();
        let descriptor = DurableSlotDescriptor {
            slot,
            profile,
            ..expected
        };
        let accepted = preview_authenticated_durable_slot(descriptor, &bytes, |d, b| {
            d == expected && b == bytes.as_slice()
        })
        .expect("authenticated listing native profile or replay refused");
        assert_eq!(accepted.descriptor, expected);
        assert_eq!(
            accepted.suffix_commands,
            if generation == 0 { 2 } else { 0 }
        );
        println!("\nAETHER_M6_LISTED_{generation}_{terminal_tick}");
    }

    #[test]
    #[ignore = "long native qualification: real 128 square world to 4096 plus two disk generations"]
    fn modern_128_rolls_a_closed_anchor_past_4096_without_extending_portable_abj() {
        use crate::{bestiary::Kind, calamity_tape::CalamityTape, journal::Journal};
        const SIDE: u16 = 128;
        const CAP: u64 = 4096;
        let seed = 4507;
        let preset = Preset::BoxWorld;
        let profile = Ruleset::V020;
        let mut source = World::new_with_ruleset(seed, preset, SIDE, profile).unwrap();
        source.calamities = CalamityTape::new_v020_proof(SIDE).unwrap();
        let mut legacy_io = Journal::new_with_ruleset(seed, preset, SIDE, profile).unwrap();
        for _ in 0..CAP {
            legacy_io.advance(&mut source).unwrap();
        }
        assert_eq!(legacy_io.replay_ticks_remaining(), 0);
        let immutable = source.canonical_bytes().unwrap();
        let bytes = legacy_io.encode();
        assert!(matches!(
            legacy_io.advance(&mut source),
            Err(JournalError::Limit)
        ));
        assert_eq!(source.canonical_bytes().unwrap(), immutable);
        assert_eq!(legacy_io.encode(), bytes);

        let scratch = Scratch::new();
        let expected = Expected {
            side: SIDE,
            ruleset: profile,
            seed,
            preset,
            generation: 0,
        };
        let zero = scratch.0.join("zero");
        let one = scratch.0.join("one");
        let two = scratch.0.join("two");
        let mut rolling = LocalSegment::capture(&source).unwrap();
        assert_eq!(rolling.stats().anchor_tick, CAP);
        let eligible = Kind::AetherDrift;
        let (x, y) = (2u16..SIDE - 2)
            .flat_map(|y| (2u16..SIDE - 2).map(move |x| (x, y)))
            .find(|&(x, y)| {
                (y - 2..=y + 2).all(|yy| {
                    (x - 2..=x + 2).all(|xx| {
                        rolling
                            .world()
                            .cell(xx, yy)
                            .is_some_and(|c| c.water_mu <= 32 && eligible.suitable(c))
                    })
                })
            })
            .expect("native dry wildlife habitat at actual capped tick");
        let Receipt::Spawn(id) = rolling
            .commit(Command::Spawn {
                x,
                y,
                kind: eligible,
            })
            .unwrap()
        else {
            panic!("spawn receipt");
        };
        for _ in 0..3 {
            rolling.advance().unwrap();
        }
        assert_eq!(
            rolling
                .commit(Command::Terrain {
                    x: 127,
                    y: 127,
                    tool: crate::Tool::Paint(EntropyMaterial::Stone)
                })
                .unwrap(),
            Receipt::Terrain
        );
        let g0 = fixture_frame(&rolling).unwrap();
        closed_file(&zero, &g0);
        let mut cold = read_closed(&zero, expected).unwrap();
        assert!(read_closed(
            &zero,
            Expected {
                ruleset: Ruleset::V010,
                ..expected
            }
        )
        .is_err());
        assert_eq!(cold.stats().tick, CAP + 3);
        assert_eq!(
            cold.world().canonical_bytes().unwrap(),
            rolling.world().canonical_bytes().unwrap()
        );
        assert_eq!(cold.world().bestiary().get(id).unwrap().id, id);
        assert_eq!(fixture_frame(&cold).unwrap(), g0);

        // Rollover retires only after exact hot/cold recapture. The
        // previous committed file stays intact for power-loss recovery.
        cold.rollover().unwrap();
        assert_eq!(
            (cold.stats().anchor_tick, cold.stats().actions),
            (CAP + 3, 0)
        );
        for _ in 0..3 {
            cold.advance().unwrap();
            rolling.advance().unwrap();
        }
        assert_eq!(
            cold.world().canonical_bytes().unwrap(),
            rolling.world().canonical_bytes().unwrap()
        );
        let g1 = fixture_frame(&cold).unwrap();
        if let Some(dir) = std::env::var_os("AETHER_M6_WITNESS_EXPORT") {
            let dir = Path::new(&dir);
            assert!(dir.is_dir());
            // Optional test artifacts are only written in a caller-owned
            // scratch directory; create_new never overwrites any file.
            closed_file(&dir.join("generation0.als"), &g0);
            closed_file(&dir.join("generation1.als"), &g1);
        }
        closed_file(&one, &g1);
        let checkpoint1 = cold.world().canonical_bytes().unwrap();
        let gen1 = Expected {
            generation: 1,
            ..expected
        };
        cold = read_closed(&one, gen1).unwrap();
        assert_eq!(cold.world().canonical_bytes().unwrap(), checkpoint1);
        cold.rollover().unwrap();
        cold.advance().unwrap();
        let g2 = fixture_frame(&cold).unwrap();
        closed_file(&two, &g2[..g2.len() - 2]);
        let fallback = read_closed(
            &two,
            Expected {
                generation: 2,
                ..expected
            },
        )
        .or_else(|_| read_closed(&one, gen1))
        .unwrap();
        assert_eq!(fallback.stats().tick, CAP + 6);
        assert_eq!(fallback.world().canonical_bytes().unwrap(), checkpoint1);
        assert_eq!(fixture_frame(&fallback).unwrap(), g1);
        assert_eq!(source.canonical_bytes().unwrap(), immutable);
        assert_eq!(legacy_io.encode(), bytes);
    }

    #[test]
    fn actual_closed_files_reopen_twice_and_truncated_newest_falls_back() {
        let scratch = Scratch::new();
        let expected = Expected {
            side: 256,
            ruleset: Ruleset::V010,
            seed: 31,
            preset: Preset::BoxWorld,
            generation: 0,
        };
        let zero = scratch.0.join("zero");
        let one = scratch.0.join("one");
        let two = scratch.0.join("two");
        let world = World::new_native_realm(31, Preset::BoxWorld, 256).unwrap();
        let mut source = LocalSegment::capture(&world).unwrap();
        let mut previous = None;
        for (generation, path, last) in [
            (0, &zero, EntropyMaterial::Stone),
            (1, &one, EntropyMaterial::Sand),
            (2, &two, EntropyMaterial::Timber),
        ] {
            source.advance().unwrap();
            let earlier = EntropyMaterial::Soil;
            for material in [earlier, last] {
                assert_eq!(
                    source
                        .commit(Command::Terrain {
                            x: 255,
                            y: 255,
                            tool: crate::Tool::Paint(material)
                        })
                        .unwrap(),
                    Receipt::Terrain
                );
            }
            let bytes = fixture_frame(&source).unwrap();
            let before = source.world().canonical_bytes().unwrap();
            let spec = Expected {
                generation,
                ..expected
            };
            if generation < 2 {
                closed_file(path, &bytes);
                source = read_closed(path, spec).unwrap();
                assert_eq!(source.world().canonical_bytes().unwrap(), before);
                assert_eq!(source.world().cell(255, 255).unwrap().material, last);
                assert_eq!(fixture_frame(&source).unwrap(), bytes);
                if generation == 1 {
                    let mut forged = bytes.clone();
                    let receipt = forged.len() - CRC - 1;
                    forged[receipt] = 2;
                    let crc_pos = forged.len() - CRC;
                    let crc = crc32_ieee(&forged[..crc_pos]);
                    forged[crc_pos..].copy_from_slice(&crc.to_le_bytes());
                    assert!(recover_frame(&forged, spec).is_err());
                    assert!(read_closed(path, Expected { seed: 32, ..spec }).is_err());
                    previous = Some(before);
                }
                source.rollover().unwrap();
            } else {
                closed_file(path, &bytes[..bytes.len() - 2]);
                let fallen = read_closed(path, spec)
                    .or_else(|_| {
                        read_closed(
                            &one,
                            Expected {
                                generation: 1,
                                ..expected
                            },
                        )
                    })
                    .unwrap();
                assert_eq!(fallen.stats().rollovers, 1);
                assert_eq!(
                    fallen.world().canonical_bytes().unwrap(),
                    previous.take().unwrap()
                );
                assert_eq!(
                    fallen.world().cell(255, 255).unwrap().material,
                    EntropyMaterial::Sand
                );
                assert_eq!(source.world().canonical_bytes().unwrap(), before);
                assert_eq!(source.stats().rollovers, 2);
            }
        }
    }
    #[test]
    fn wildlife_spawn_receipt_and_real_movement_survive_two_file_generations() {
        use crate::bestiary::Kind;
        let scratch = Scratch::new();
        let zero = scratch.0.join("zero");
        let one = scratch.0.join("one");
        let seed = 31;
        let mut hot =
            LocalSegment::capture(&World::new_native_realm(seed, Preset::BoxWorld, 256).unwrap())
                .unwrap();
        let open = Expected {
            side: 256,
            ruleset: Ruleset::V010,
            seed,
            preset: Preset::BoxWorld,
            generation: 0,
        };
        // Choose a genuinely walkable patch, not a synthetic wildlife state.
        let kind = Kind::AetherDrift;
        let (x, y) = (2u16..254)
            .flat_map(|y| (2u16..254).map(move |x| (x, y)))
            .find(|&(x, y)| {
                (y - 2..=y + 2).all(|yy| {
                    (x - 2..=x + 2).all(|xx| {
                        hot.world()
                            .cell(xx, yy)
                            .is_some_and(|c| c.water_mu <= 32 && kind.suitable(c))
                    })
                })
            })
            .unwrap();
        let command = Command::Spawn { x, y, kind };
        let Receipt::Spawn(id) = hot.commit(command).unwrap() else {
            panic!("native wildlife did not spawn");
        };
        let old = fixture_frame(&hot).unwrap();
        assert_eq!(&old[..4], b"ALS1");
        let mut forged = old.clone();
        let receipt_id = forged.len() - CRC - 8;
        forged[receipt_id..receipt_id + 8]
            .copy_from_slice(&id.checked_add(1).unwrap().to_le_bytes());
        let crc_pos = forged.len() - CRC;
        let crc = crc32_ieee(&forged[..crc_pos]);
        forged[crc_pos..].copy_from_slice(&crc.to_le_bytes());
        assert!(matches!(
            recover_frame(&forged, open),
            Err(SegmentError::ReplayDiverged)
        ));
        closed_file(&zero, &old);
        let mut cold = read_closed(&zero, open).unwrap();
        assert_eq!(
            cold.world().canonical_bytes().unwrap(),
            hot.world().canonical_bytes().unwrap()
        );
        assert_eq!(fixture_frame(&cold).unwrap(), old);
        let mut moved = false;
        for _ in 0..8 {
            cold.advance().unwrap();
            hot.advance().unwrap();
            let a = cold.world().bestiary().get(id).unwrap();
            let b = hot.world().bestiary().get(id).unwrap();
            assert_eq!((a.id, a.x, a.y, a.age_ticks), (b.id, b.x, b.y, b.age_ticks));
            assert_eq!(
                cold.world().canonical_bytes().unwrap(),
                hot.world().canonical_bytes().unwrap()
            );
            moved |= (a.x, a.y) != (x, y);
        }
        assert!(
            moved,
            "observed authoritative wildlife should leave its spawn cell"
        );
        cold.rollover().unwrap();
        let bytes = fixture_frame(&cold).unwrap();
        assert_eq!(&bytes[..4], b"ALS0"); // actor now belongs to native anchor, not another spawn
        closed_file(&one, &bytes);
        let mut again = read_closed(
            &one,
            Expected {
                generation: 1,
                ..open
            },
        )
        .unwrap();
        assert_eq!(
            again.world().canonical_bytes().unwrap(),
            hot.world().canonical_bytes().unwrap()
        );
        assert_eq!(fixture_frame(&again).unwrap(), bytes);
        again.advance().unwrap();
        hot.advance().unwrap();
        assert_eq!(
            again.world().canonical_bytes().unwrap(),
            hot.world().canonical_bytes().unwrap()
        );
        assert!(again.world().bestiary().get(id).is_some());
    }
}
