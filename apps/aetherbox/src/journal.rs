//! ABJ1/ABJ2/ABJ3/ABJ4/ABJ5/ABJ6/ABJ7/ABJ8/ABJ9 bounded replay saves. Serialization contains world-space accepted
//! commands, not view state, engine pointers, queued audio or widget actions.
use crate::{
    bestiary::{BestiaryError, Kind},
    civilizations::Culture,
    powers::{self, Age, BrushShape, Direction, Intensity, Power, PowerInput, PowerReceipt},
    Input, Preset, Tool, World, WorldError,
};
use eidolith::{entropy::EntropyMaterial, nexus::crc32_ieee};

#[path = "frontier_rollover.rs"]
pub mod rollover;

#[cfg(test)]
#[path = "forge_identity.rs"]
mod forge_identity;

pub const MAX_COMMANDS: usize = 8192;
pub const MAX_TICK: u64 = 65_536;
pub const MAX_CELL_STEPS: u64 = 67_108_864;
/// Frontier extends the replay budget, never the accepted cost of old saves.
pub const FRONTIER_CELL_STEPS: u64 = MAX_CELL_STEPS * 8;
const HEADER: usize = 28;
const RECORD: usize = 32;
const CHECKSUM: usize = 4;
// ABJ2 preserves each original 32-byte record verbatim. Only tag 18 has a
// trailing fixed-size canonical ETH1 card; there are no caller-owned lengths.
const CARD_BYTES: usize = crate::trait_cards::CARD_BYTES;
const IMPORT_TAG: u8 = 18;
const _: () = assert!(CARD_BYTES == 228);
pub const MAX_BYTES: usize = HEADER + MAX_COMMANDS * RECORD + CHECKSUM;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Brush {
    pub shape: BrushShape,
    pub radius: u8,
    pub intensity: Intensity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(clippy::large_enum_variant)] // Import owns fixed bytes; no borrowed data or extra allocation.
pub enum Command {
    AssignFarmhand(u64),
    ClearFarmhand(u32),
    LaunchMigrant {
        source: u32,
        worker: u32,
        x: u16,
        y: u16,
    },
    RecallMigrant(u32),
    SetCivicExpansion(bool),
    Siltweave(crate::siltweave::SiltweaveSpec),
    Wardglint(crate::wardglint::Request),
    Tornado(crate::tornadoes::StormSpec),
    StarfallScatter {
        x: u16,
        y: u16,
        brush: Brush,
    },
    BuildFootbridge(crate::footbridges::BridgeSpec),
    BridgeCaravan {
        origin: u32,
        destination: u32,
        bridge: u32,
    },
    Skyfront(crate::skyfronts::FrontSpec),
    AgeCycle(bool),
    Supply {
        origin: u32,
        destination: u32,
    },
    Fortify(u32),
    PlantCrop {
        town: u32,
        x: u16,
        y: u16,
    },
    HarvestCrop(u64),
    SendSettlers {
        x: u16,
        y: u16,
        culture: Culture,
    },
    CancelSettlers {
        id: u64,
    },
    Tide(crate::tide_call::TideSpec),
    DeploySpecimen {
        x: u16,
        y: u16,
        entry: crate::specimen_studio::CatalogEntry,
        stage: eidolith_ethelia::blueprint::DevelopmentalStage,
        design: u32,
    },
    Aethermire {
        x: u16,
        y: u16,
    },
    ShepherdPull {
        x: u16,
        y: u16,
    },
    RuneOfChance {
        x: u16,
        y: u16,
    },
    Biome {
        x: u16,
        y: u16,
        profile: crate::biome_brush::Profile,
    },
    Gale {
        x: u16,
        y: u16,
        radius: u8,
        spin: crate::gales::Spin,
    },
    SpawnExotic {
        recipe: crate::exotics::Recipe,
        x: u16,
        y: u16,
    },
    SeedRunes {
        origin: [u16; 2],
        size: [u8; 2],
        rule: crate::runic_patterns::Rule,
        stamp: crate::runic_patterns::Stamp,
    },
    ClearRunes,
    Import {
        x: u16,
        y: u16,
        card: [u8; CARD_BYTES],
    },
    Decree {
        a: u32,
        b: u32,
        kind: crate::civilizations::Decree,
    },
    Populate {
        requested: u16,
    },
    PopulationLod {
        rx: u8,
        ry: u8,
        lod: crate::population::Lod,
    },
    Relocate {
        id: u64,
        x: u16,
        y: u16,
    },
    Uplift {
        id: u64,
        x: u16,
        y: u16,
    },
    DriveCalamity {
        id: u32,
        dx: i8,
        dy: i8,
    },
    ReleaseCalamity {
        id: u32,
    },
    /// Reserved opcode 52 under opt-in ABJ8 (tag 51 reserved for PR 1 NavalSiege).
    CalamityBurst {
        id: u32,
        dx: i8,
        dy: i8,
    },
    /// Reserved opcode 53 under opt-in ABJ8.
    MagmaVent {
        x: u16,
        y: u16,
        brush: Brush,
    },
    /// ABJ9 opcode 54. Operates on the exact existing world-space field actor.
    AwakenGrove { id: u64, x: u16, y: u16 },
    Summon {
        kind: crate::calamities::CalamityKind,
        x: u16,
        y: u16,
    },
    Ward {
        id: u32,
        x: u16,
        y: u16,
    },
    Affliction {
        id: u64,
        effect: crate::bestiary::AfflictionEffect,
    },
    Terrain {
        x: u16,
        y: u16,
        tool: Tool,
    },
    Found {
        x: u16,
        y: u16,
        culture: Culture,
    },
    Spawn {
        x: u16,
        y: u16,
        kind: Kind,
    },
    Breed {
        x: u16,
        y: u16,
        parent_a: u64,
        parent_b: u64,
    },
    Age(Age),
    Power {
        x: u16,
        y: u16,
        power: Power,
        direction: Direction,
        brush: Option<Brush>,
    },
    /// Live organism phenotype edit: 0 Body, 1 Glow, 2 Sheen.
    Trait {
        id: u64,
        slot: u8,
        value_permille: u16,
    },
    Raid {
        origin: u32,
        destination: u32,
    },
    NavalSiege {
        origin: u32,
        destination: u32,
    },
    Voyage {
        origin: u32,
        destination: u32,
    },
    LandCaravan {
        origin: u32,
        destination: u32,
    },
    CancelLandCaravan(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Receipt {
    FarmhandAssigned {
        town: u32,
        order: crate::FarmhandOrder,
    },
    FarmhandCleared(u32),
    MigrantLaunched(u32),
    MigrantRecallRequested(u32),
    CivicExpansionSet(bool),
    SiltweaveSettled(crate::siltweave::SiltweaveReceipt),
    Wardglint(crate::wardglint::Plan),
    Tornado(u32),
    StarfallScattered(crate::StarfallScatterReceipt),
    FootbridgeBuilt(u32),
    Skyfront(u32),
    AgeCycle(bool),
    Fortified,
    CropPlanted(u64),
    CropHarvested(crate::crop_plots::CropReceipt),
    Settlers(u64),
    SettlersCancelled,
    Tide(crate::tide_call::TideReceipt),
    SpecimenDeployed(u64),
    Aethermire(u16),
    ShepherdPull(crate::godcraft::PullReceipt),
    RuneOfChance(crate::godcraft::ChanceReceipt),
    Biome(bool),
    Gale(crate::GaleReceipt),
    ExoticSpawned(u32),
    RunesSeeded(u16),
    RunesCleared(bool),
    Imported(u64),
    Decreed,
    Populated(u16),
    LodSet,
    Relocated,
    Chartered(u32),
    Driven,
    Released,
    CalamityBurst(u16),
    MagmaVent(PowerReceipt),
    GroveAwakened { id: u64, vegetation_spent: u16 },
    Summoned(u32),
    Warded(u16),
    Affliction,
    Terrain,
    Found(u32),
    Spawn(u64),
    Breed(u64),
    Age(bool),
    Power(PowerReceipt),
    Trait,
    Voyage,
    LandCaravan(u32),
    LandCaravanCancelled,
}

#[derive(Debug)]
pub enum JournalError {
    Envelope,
    Checksum,
    Limit,
    WorldMismatch,
    CommandRejected,
    InvalidRecord,
    World(WorldError),
    Bestiary(BestiaryError),
    Siltweave(crate::siltweave::SiltweaveError),
}

impl std::fmt::Display for JournalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AETHERB0X journal: {self:?}")
    }
}
impl std::error::Error for JournalError {}
impl From<WorldError> for JournalError {
    fn from(value: WorldError) -> Self {
        Self::World(value)
    }
}
impl From<BestiaryError> for JournalError {
    fn from(value: BestiaryError) -> Self {
        Self::Bestiary(value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Entry {
    tick: u64,
    command: Command,
}

#[derive(Debug)]
pub struct Journal {
    anchor: Option<rollover::Anchor>,
    seed: u64,
    preset: Preset,
    side: u16,
    ruleset: crate::Ruleset,
    frontier: bool,
    peaceful: bool,
    // Absent in every pre-Dominion world. Set only by an explicit new owner.
    independent: Option<bool>,
    tick: u64,
    entries: Vec<Entry>,
    imports: usize,
}

/// Metadata from structural ABJ validation only. A successfully decoded
/// history may still contain commands the live simulation would reject.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct JournalDescriptor {
    pub(crate) seed: u64,
    pub(crate) preset: Preset,
    pub(crate) side: u16,
    pub(crate) terminal_tick: u64,
    pub(crate) actions: usize,
}

impl Journal {
    pub fn new(seed: u64, preset: Preset, side: u16) -> Result<Self, JournalError> {
        Self::new_with_ruleset(seed, preset, side, crate::Ruleset::V010)
    }

    pub fn new_with_ruleset(
        seed: u64,
        preset: Preset,
        side: u16,
        ruleset: crate::Ruleset,
    ) -> Result<Self, JournalError> {
        Self::create(seed, preset, side, ruleset, false, None)
    }

    pub fn new_frontier(seed: u64, preset: Preset, side: u16) -> Result<Self, JournalError> {
        Self::create(seed, preset, side, crate::Ruleset::V020, true, None)
    }

    pub fn new_dominion(
        seed: u64, preset: Preset, side: u16, peaceful: bool, independent: bool,
    ) -> Result<Self, JournalError> {
        let mut journal = Self::create(seed, preset, side, crate::Ruleset::V020, true, Some(independent))?;
        journal.peaceful = peaceful;
        Ok(journal)
    }

    fn header_rules(&self) -> u8 {
        if self.frontier {
            crate::lineage::frontier_flags(self.peaceful, self.independent)
        } else {
            self.ruleset as u8
        }
    }

    pub fn new_peaceful_frontier(seed: u64, preset: Preset, side: u16) -> Result<Self, JournalError> {
        let mut journal = Self::new_frontier(seed,preset,side)?;
        journal.peaceful=true;
        Ok(journal)
    }

    fn create(
        seed: u64,
        preset: Preset,
        side: u16,
        ruleset: crate::Ruleset,
        frontier: bool,
        independent: Option<bool>,
    ) -> Result<Self, JournalError> {
        // Mirror the wire decoder before callers can write an unreadable ABJ.
        if preset.is_forged() && independent.is_none() {
            return Err(JournalError::Envelope);
        }
        check_budget(side, 0, frontier)?;
        Ok(Self {
            anchor: None,
            seed,
            preset,
            side,
            ruleset,
            frontier,
            peaceful: false,
            independent,
            tick: 0,
            entries: Vec::new(),
            imports: 0,
        })
    }

    pub fn ruleset(&self) -> crate::Ruleset {
        self.ruleset
    }

    pub fn tick(&self) -> u64 {
        self.tick
    }

    pub(crate) fn footbridge_builds(
        &self,
    ) -> impl Iterator<Item = crate::footbridges::BridgeSpec> + '_ {
        self.entries.iter().filter_map(|entry| match entry.command {
            Command::BuildFootbridge(spec) => Some(spec),
            _ => None,
        })
    }

    pub(crate) fn has_land_caravans(&self) -> bool {
        self.entries.iter().any(|entry| {
            matches!(
                entry.command,
                Command::LandCaravan { .. } | Command::BridgeCaravan { .. }
            )
        })
    }

    pub(crate) fn tornado_casts(&self) -> u32 {
        self.entries
            .iter()
            .filter(|entry| matches!(entry.command, Command::Tornado(_)))
            .count() as u32
    }

    /// Read-only explicit ceiling of this replay-only save envelope.
    pub fn replay_ticks_remaining(&self) -> u64 {
        if self.is_rolling() { return rollover::LAST_TICK.saturating_sub(self.tick); }
        let cell_steps = u64::from(self.side).pow(2);
        let steps = if self.frontier { FRONTIER_CELL_STEPS } else { MAX_CELL_STEPS };
        MAX_TICK
            .min(steps / cell_steps)
            .saturating_sub(self.tick)
    }

    fn same_session(&self, world: &World) -> Result<(), JournalError> {
        if (
            world.seed(),
            world.preset,
            world.side(),
            world.tick(),
            world.ruleset(),
            world.is_frontier(),
            world.civilizations().peaceful(),
            world.civilizations().dominion_law(),
        ) != (self.seed, self.preset, self.side, self.tick, self.ruleset, self.frontier,
              self.peaceful, self.independent)
        {
            return Err(JournalError::WorldMismatch);
        }
        Ok(())
    }

    /// Validate recording capacity before applying the authoritative command.
    /// Failed commands are never appended. Run all session mutations through
    /// this API so the journal retains the full history.
    pub fn commit(&mut self, world: &mut World, command: Command) -> Result<Receipt, JournalError> {
        self.same_session(world)?;
        if self.is_rolling() { return self.commit_rolling(world,command); }
        let new_imports = self.imports + usize::from(matches!(&command, Command::Import { .. }));
        if self.entries.len() == MAX_COMMANDS
            || encoded_len(self.entries.len() + 1, new_imports) > MAX_BYTES
        {
            return Err(JournalError::Limit);
        }
        let e = Entry {
            tick: self.tick,
            command,
        };
        check_command(command, self.side)?;
        self.entries
            .try_reserve(1)
            .map_err(|_| JournalError::Limit)?;
        let result = apply(world, e)?;
        self.entries.push(e);
        self.imports = new_imports;
        Ok(result)
    }

    pub fn advance(&mut self, world: &mut World) -> Result<(), JournalError> {
        self.same_session(world)?;
        if self.is_rolling() { return self.advance_rolling(world); }
        check_budget(
            self.side,
            self.tick.checked_add(1).ok_or(JournalError::Limit)?,
            self.frontier,
        )?;
        world.advance()?;
        self.tick += 1;
        debug_assert_eq!(world.tick(), self.tick);
        Ok(())
    }

    /// A private rolling owner cannot export a complete ABJ. Return an
    /// invalid, zero-length buffer so the portable writer fails closed.
    pub fn encode(&self) -> Vec<u8> {
        if self.is_rolling() { return Vec::new(); }
        let mut out = Vec::with_capacity(encoded_len(self.entries.len(), self.imports));
        out.extend_from_slice(journal_magic(self.ruleset, &self.entries, self.imports, self.frontier));
        out.extend_from_slice(&self.seed.to_le_bytes());
        out.extend_from_slice(&self.side.to_le_bytes());
        out.push(encode_enum(&PRESETS, self.preset));
        out.push(self.header_rules());
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        for &e in &self.entries {
            out.extend_from_slice(&encode_entry(e));
            if let Command::Import { card, .. } = &e.command {
                out.extend_from_slice(card);
            }
        }
        out.extend_from_slice(&crc32_ieee(&out).to_le_bytes());
        out
    }

    /// Reads a complete bounded ABJ1–ABJ9 history through the existing
    /// canonical decoder. Does not start a World, execute a tick, authorize
    /// snapshot activation, or substitute for behavioral replay validation.
    pub(crate) fn describe(bytes: &[u8]) -> Result<JournalDescriptor, JournalError> {
        Self::parse_for_local_cache(bytes).map(|(_, descriptor)| descriptor)
    }

    /// Keep the structurally validated journal and descriptor from a single
    /// parse. Callers must independently authorize a matching local cache;
    /// this function does not verify any gameplay in the recovered history.
    pub(crate) fn parse_for_local_cache(
        bytes: &[u8],
    ) -> Result<(Self, JournalDescriptor), JournalError> {
        let parsed = Self::decode(bytes)?;
        let descriptor = JournalDescriptor {
            seed: parsed.seed,
            preset: parsed.preset,
            side: parsed.side,
            terminal_tick: parsed.tick,
            actions: parsed.entries.len(),
        };
        Ok((parsed, descriptor))
    }

    /// Parse first, then replay to a fresh World. An invalid/unsatisfiable
    /// input cannot alter the caller's current World or disk copy.
    pub fn reopen(bytes: &[u8]) -> Result<(Self, World), JournalError> {
        let journal = Self::decode(bytes)?;
        let mut world = if let Some(independent) = journal.independent {
            World::new_dominion(journal.seed, journal.preset, journal.side, journal.peaceful, independent)?
        } else if journal.peaceful {
            World::new_peaceful_frontier(journal.seed, journal.preset, journal.side)?
        } else if journal.frontier {
            World::new_frontier(journal.seed, journal.preset, journal.side)?
        } else {
            World::new_with_ruleset(journal.seed, journal.preset, journal.side, journal.ruleset)?
        };
        for &e in &journal.entries {
            while world.tick() < e.tick {
                world.advance()?;
            }
            apply(&mut world, e)?;
        }
        while world.tick() < journal.tick {
            world.advance()?;
        }
        world.take_sound_events();
        Ok((journal, world))
    }

    fn decode(bytes: &[u8]) -> Result<Self, JournalError> {
        if !(HEADER + CHECKSUM..=MAX_BYTES).contains(&bytes.len())
            || !matches!(
                &bytes[..4],
                b"ABJ1" | b"ABJ2" | b"ABJ3" | b"ABJ4" | b"ABJ5" | b"ABJ6" | b"ABJ7" | b"ABJ8" | b"ABJ9" | b"ABJF"
            )
        {
            return Err(JournalError::Envelope);
        }
        let frontier = &bytes[..4] == b"ABJF";
        let peaceful = bytes[15] & 0x40 != 0;
        if frontier != (bytes[15] & 0x80 != 0) || peaceful && !frontier {
            return Err(JournalError::Envelope);
        }
        let independent = match bytes[15] & 0x30 {
            0 => None,
            0x20 if frontier => Some(true),
            0x30 if frontier => Some(false),
            _ => return Err(JournalError::Envelope),
        };
        let ruleset = crate::Ruleset::from_byte(bytes[15] & 0x0f).ok_or(JournalError::Envelope)?;
        let is_v020 = matches!(&bytes[..4], b"ABJ8" | b"ABJ9" | b"ABJF");
        if is_v020 != (ruleset == crate::Ruleset::V020) {
            return Err(JournalError::Envelope);
        }
        let imports_allowed = &bytes[..4] != b"ABJ1";
        let end = bytes.len() - CHECKSUM;
        if crc32_ieee(&bytes[..end]) != u32_at(bytes, end) {
            return Err(JournalError::Checksum);
        }
        let seed = u64_at(bytes, 4);
        let side = u16_at(bytes, 12);
        let preset = decode_enum(&PRESETS, bytes[14])?;
        if preset.is_forged() && independent.is_none() {
            return Err(JournalError::Envelope);
        }
        let tick = u64_at(bytes, 16);
        let count = u32_at(bytes, 24) as usize;
        check_budget(side, tick, frontier)?;
        if count > MAX_COMMANDS {
            return Err(JournalError::Limit);
        }
        let minimum_end = HEADER + count * RECORD;
        let extra = end.checked_sub(minimum_end).ok_or(JournalError::Envelope)?;
        let expected_imports = extra / CARD_BYTES;
        if (!imports_allowed && extra != 0)
            || (imports_allowed && (extra % CARD_BYTES != 0 || expected_imports > count))
        {
            return Err(JournalError::Envelope);
        }
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(count)
            .map_err(|_| JournalError::Limit)?;
        let mut prev_tick = 0;
        let mut pos = HEADER;
        let mut imports = 0;
        for _ in 0..count {
            let head = bytes[..end]
                .get(pos..pos + RECORD)
                .ok_or(JournalError::Envelope)?;
            pos += RECORD;
            let e = if imports_allowed && head[8] == IMPORT_TAG {
                let card = bytes[..end]
                    .get(pos..pos + CARD_BYTES)
                    .ok_or(JournalError::Envelope)?
                    .try_into()
                    .map_err(|_| JournalError::Envelope)?;
                pos += CARD_BYTES;
                imports += 1;
                let e = Entry {
                    tick: u64_at(head, 0),
                    command: Command::Import {
                        x: u16_at(head, 9),
                        y: u16_at(head, 11),
                        card,
                    },
                };
                if encode_entry(e) != head {
                    return Err(JournalError::InvalidRecord);
                }
                e
            } else {
                decode_entry(head)?
            };
            if e.tick < prev_tick || e.tick > tick {
                return Err(JournalError::InvalidRecord);
            }
            if ruleset == crate::Ruleset::V010 && matches!(e.command, Command::NavalSiege { .. }) {
                return Err(JournalError::InvalidRecord);
            }
            prev_tick = e.tick;
            if independent.is_none() && matches!(e.command,
                Command::Found { culture: Culture::Rivetkin, .. }
                | Command::SendSettlers { culture: Culture::Rivetkin, .. })
            {
                return Err(JournalError::InvalidRecord);
            }
            check_command(e.command, side)?;
            if ruleset == crate::Ruleset::V010
                && matches!(
                    e.command,
                    Command::CalamityBurst { .. } | Command::MagmaVent { .. } | Command::AwakenGrove { .. }
                )
            {
                return Err(JournalError::Envelope);
            }
            entries.push(e);
        }
        if pos != end
            || imports != expected_imports
            || journal_magic(ruleset, &entries, imports, frontier) != &bytes[..4]
        {
            return Err(JournalError::Envelope);
        }
        Ok(Self {
            anchor: None,
            seed,
            preset,
            side,
            ruleset,
            frontier,
            peaceful,
            independent,
            tick,
            entries,
            imports,
        })
    }
}

// Unchanged V020 histories keep ABJ8; only an accepted awakening promotes
// the envelope to ABJ9 without changing the simulation ruleset. Legacy journals
// keep the highest native feature marker justified by their accepted records.
fn journal_magic(ruleset: crate::Ruleset, entries: &[Entry], imports: usize, frontier: bool) -> &'static [u8; 4] {
    if frontier {
        return b"ABJF";
    }
    if ruleset == crate::Ruleset::V020 {
        if entries.iter().any(|e| matches!(e.command, Command::AwakenGrove { .. })) {
            b"ABJ9"
        } else {
            b"ABJ8"
        }
    } else if entries.iter().any(|e| matches!(e.command, Command::Siltweave(_))) {
        b"ABJ7"
    } else if entries.iter().any(|e| matches!(e.command, Command::SetCivicExpansion(_))) {
        b"ABJ6"
    } else if entries.iter().any(|e| {
        matches!(e.command, Command::LaunchMigrant { .. } | Command::RecallMigrant(_))
    }) {
        b"ABJ5"
    } else if entries.iter().any(|e| {
        matches!(
            e.command,
            Command::AssignFarmhand(_) | Command::ClearFarmhand(_)
        )
    }) {
        b"ABJ4"
    } else if entries
        .iter()
        .any(|e| matches!(e.command, Command::Wardglint(_)))
    {
        b"ABJ3"
    } else if imports > 0 {
        b"ABJ2"
    } else {
        b"ABJ1"
    }
}

fn encoded_len(count: usize, imports: usize) -> usize {
    HEADER + count * RECORD + imports * CARD_BYTES + CHECKSUM
}

fn check_budget(side: u16, tick: u64, frontier: bool) -> Result<(), JournalError> {
    let (valid, steps) = if frontier {
        (matches!(side, 64 | 96 | 128 | 256), FRONTIER_CELL_STEPS)
    } else {
        ((16..=128).contains(&side), MAX_CELL_STEPS)
    };
    if !valid || tick > MAX_TICK || tick.saturating_mul(u64::from(side).pow(2)) > steps
    {
        return Err(JournalError::Limit);
    }
    Ok(())
}

fn check_command(c: Command, side: u16) -> Result<(), JournalError> {
    let (x, y) = match c {
        Command::Siltweave(spec) => {
            if spec.radius > crate::siltweave::MAX_RADIUS {
                return Err(JournalError::InvalidRecord);
            }
            (spec.x, spec.y)
        }
        Command::SetCivicExpansion(_) => return Ok(()),
        Command::LaunchMigrant { source, worker, x, y } => {
            if source == 0 || worker == 0 {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::RecallMigrant(id) => {
            return if id > 0 { Ok(()) } else { Err(JournalError::InvalidRecord) };
        }
        Command::AssignFarmhand(plot) => {
            return if plot > 0 {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::ClearFarmhand(town) => {
            return if (1..=12).contains(&town) {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::Wardglint(r) => {
            return if (1..=12).contains(&r.town)
                && r.defender > 0
                && r.hostile > 0
                && r.hostile != r.defender
            {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::Fortify(town) | Command::CancelLandCaravan(town) => {
            return if town > 0 {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::HarvestCrop(id) => {
            return if id > 0 {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::PlantCrop { town, x, y } => {
            if town == 0 {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::SendSettlers { x, y, culture } => {
            if !Culture::DOMINION.contains(&culture) {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::CancelSettlers { id } => {
            return if id != 0 {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::BuildFootbridge(spec) => {
            if spec.town == 0 {
                return Err(JournalError::InvalidRecord);
            }
            spec.wet
        }
        Command::BridgeCaravan {
            origin,
            destination,
            bridge,
        } => {
            return if origin != 0
                && destination != 0
                && origin != destination
                && (1..=crate::footbridges::MAX_BRIDGES as u32).contains(&bridge)
            {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            };
        }
        Command::StarfallScatter { x, y, brush } => {
            if brush.radius > 6 {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::Tornado(spec) => {
            use crate::tornadoes::{MAX_RADIUS, MAX_STEPS, MIN_RADIUS};
            if !(MIN_RADIUS..=MAX_RADIUS).contains(&spec.radius)
                || !(1..=MAX_STEPS).contains(&spec.steps)
            {
                return Err(JournalError::InvalidRecord);
            }
            spec.center
        }
        Command::Skyfront(spec) => {
            if spec.half_width > crate::skyfronts::MAX_HALF_WIDTH
                || !(1..=crate::skyfronts::MAX_STEPS).contains(&spec.steps)
            {
                return Err(JournalError::InvalidRecord);
            }
            (spec.x, spec.y)
        }
        Command::Tide(spec) => {
            if spec.half_width > crate::tide_call::MAX_HALF_WIDTH
                || !(1..=crate::tide_call::MAX_REACH).contains(&spec.reach)
            {
                return Err(JournalError::InvalidRecord);
            }
            (spec.x, spec.y)
        }
        Command::DeploySpecimen { x, y, entry, .. } => {
            if !entry.is_preferred() {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::Aethermire { x, y }
        | Command::Biome { x, y, .. }
        | Command::ShepherdPull { x, y }
        | Command::RuneOfChance { x, y } => (x, y),
        Command::Gale { x, y, radius, .. } => {
            if !(1..=crate::gales::MAX_RADIUS).contains(&radius) {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::SpawnExotic { x, y, .. } => (x, y),
        Command::ClearRunes => return Ok(()),
        Command::SeedRunes {
            origin: [x, y],
            size: [w, h],
            stamp,
            ..
        } => {
            if w == 0
                || h == 0
                || w > crate::runic_patterns::MAX_SIDE
                || h > crate::runic_patterns::MAX_SIDE
                || x.saturating_add(u16::from(w)) > side
                || y.saturating_add(u16::from(h)) > side
                || matches!(stamp,crate::runic_patterns::Stamp::Scatter{density_permille,..} if density_permille>1000)
            {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::Import { x, y, ref card } => {
            crate::trait_cards::TraitCard::import_eth1(card)
                .map_err(|_| JournalError::InvalidRecord)?;
            (x, y)
        }
        Command::Decree { a, b, .. } => {
            return if a > 0 && b > 0 && a != b {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::Populate { requested } => {
            return if (1..=crate::population::MAX_POPULATION).contains(&usize::from(requested)) {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::PopulationLod { rx, ry, .. } => {
            let width = (side + 15) / 16;
            return if u16::from(rx) < width && u16::from(ry) < width {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            };
        }
        Command::Relocate { id, x, y } | Command::Uplift { id, x, y } => {
            if id == 0 {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::DriveCalamity { id, dx, dy } => {
            return if id > 0 && (-1..=1).contains(&dx) && (-1..=1).contains(&dy) {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::ReleaseCalamity { id } => {
            return if id > 0 {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::CalamityBurst { id, dx, dy } => {
            return if id > 0 && (-1..=1).contains(&dx) && (-1..=1).contains(&dy) && (dx != 0 || dy != 0)
            {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::AwakenGrove { id, x, y } => {
            if !crate::field_specimens::valid_field_id(id) {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::MagmaVent { x, y, brush } => {
            if brush.radius > 4 {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::Summon { x, y, .. } => (x, y),
        Command::Ward { id, x, y } => {
            if id == 0 {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::Affliction { id, .. } => {
            return if id > 0 {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            }
        }
        Command::Age(_) | Command::AgeCycle(_) => return Ok(()),
        Command::Trait {
            id,
            slot,
            value_permille,
        } => {
            return if id > 0
                && crate::trait_book::TraitSlot::from_byte(slot).is_some()
                && value_permille <= 1000
            {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            };
        }
        Command::Supply {
            origin,
            destination,
        }
        | Command::Raid {
            origin,
            destination,
        }
        | Command::NavalSiege {
            origin,
            destination,
        }
        | Command::Voyage {
            origin,
            destination,
        }
        | Command::LandCaravan {
            origin,
            destination,
        } => {
            return if origin > 0 && destination > 0 && origin != destination {
                Ok(())
            } else {
                Err(JournalError::InvalidRecord)
            };
        }
        Command::Terrain { x, y, tool } => {
            if let Tool::Paint(m) = tool {
                if !PAINT.contains(&m) {
                    return Err(JournalError::InvalidRecord);
                }
            }
            (x, y)
        }
        Command::Found { x, y, .. } | Command::Spawn { x, y, .. } => (x, y),
        Command::Breed {
            x,
            y,
            parent_a,
            parent_b,
        } => {
            if parent_a == parent_b {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
        Command::Power { x, y, brush, .. } => {
            if brush.is_some_and(|b| b.radius > 6) {
                return Err(JournalError::InvalidRecord);
            }
            (x, y)
        }
    };
    if x >= side || y >= side {
        return Err(JournalError::InvalidRecord);
    }
    Ok(())
}

fn apply(w: &mut World, e: Entry) -> Result<Receipt, JournalError> {
    let tick = e.tick;
    Ok(match e.command {
        Command::Siltweave(spec) => {
            Receipt::SiltweaveSettled(w.cast_siltweave(spec).map_err(JournalError::Siltweave)?)
        }
        Command::SetCivicExpansion(enabled) => {
            if w.civic_expansion() == enabled {
                return Err(JournalError::CommandRejected);
            }
            w.set_civic_expansion(enabled)?;
            Receipt::CivicExpansionSet(enabled)
        }
        Command::LaunchMigrant { source, worker, x, y } => {
            Receipt::MigrantLaunched(w.launch_migration(source, worker, x, y)?)
        }
        Command::RecallMigrant(id) => {
            w.recall_migration(id)?;
            Receipt::MigrantRecallRequested(id)
        }
        Command::AssignFarmhand(plot) => {
            let (town, order) = w.assign_farmhand(plot)?;
            Receipt::FarmhandAssigned { town, order }
        }
        Command::ClearFarmhand(town) => {
            if !w.clear_farmhand(town) {
                return Err(JournalError::CommandRejected);
            }
            Receipt::FarmhandCleared(town)
        }
        Command::Wardglint(r) => Receipt::Wardglint(w.cast_wardglint(r)?),
        Command::BuildFootbridge(spec) => Receipt::FootbridgeBuilt(w.build_footbridge(spec)?),
        Command::BridgeCaravan {
            origin,
            destination,
            bridge,
        } => Receipt::LandCaravan(w.launch_bridge_caravan(origin, destination, bridge)?),
        Command::StarfallScatter { x, y, brush } => Receipt::StarfallScattered(
            w.starfall_scatter(x, y, brush.shape, brush.radius, brush.intensity)?,
        ),
        Command::Tornado(spec) => Receipt::Tornado(w.cast_tornado(spec)?),
        Command::Skyfront(spec) => Receipt::Skyfront(w.cast_skyfront(spec)?),
        Command::AgeCycle(enabled) => Receipt::AgeCycle(w.set_age_cycle(enabled)?),
        Command::Fortify(town) => {
            w.build_fort(town)?;
            Receipt::Fortified
        }
        Command::PlantCrop { town, x, y } => Receipt::CropPlanted(w.plant_crop(town, x, y)?),
        Command::HarvestCrop(id) => Receipt::CropHarvested(w.harvest_crop(id)?),

        Command::SendSettlers { x, y, culture } => {
            Receipt::Settlers(w.send_settlers(culture, x, y)?)
        }
        Command::CancelSettlers { id } => {
            w.cancel_settlers(id)?;
            Receipt::SettlersCancelled
        }

        Command::Tide(spec) => Receipt::Tide(w.cast_tide(spec)?),
        Command::DeploySpecimen {
            x,
            y,
            entry,
            stage,
            design,
        } => Receipt::SpecimenDeployed(w.deploy_specimen(entry, stage, design, x, y)?),
        Command::Aethermire { x, y } => Receipt::Aethermire(w.cast_mire(x, y)?),
        Command::Biome { x, y, profile } => Receipt::Biome(w.paint_biome(profile, x, y)?),
        Command::ShepherdPull { x, y } => {
            Receipt::ShepherdPull(crate::godcraft::shepherd_pull(w, x, y)?)
        }
        Command::RuneOfChance { x, y } => {
            Receipt::RuneOfChance(crate::godcraft::rune_of_chance(w, x, y)?)
        }
        Command::Gale { x, y, radius, spin } => Receipt::Gale(w.gale(x, y, radius, spin)?),
        Command::SpawnExotic { recipe, x, y } => {
            Receipt::ExoticSpawned(w.spawn_exotic(recipe, x, y)?)
        }
        Command::SeedRunes {
            origin,
            size,
            rule,
            stamp,
        } => Receipt::RunesSeeded(w.seed_runes(origin, size, rule, stamp)?),
        Command::ClearRunes => Receipt::RunesCleared(w.clear_runes()),
        Command::Import { x, y, ref card } => Receipt::Imported(w.import_creature(card, x, y)?),
        Command::Decree { a, b, kind } => {
            w.decree(a, b, kind)?;
            Receipt::Decreed
        }
        Command::Populate { requested } => Receipt::Populated(w.populate(requested)?),
        Command::PopulationLod { rx, ry, lod } => {
            w.set_population_lod(rx, ry, lod)?;
            Receipt::LodSet
        }
        Command::Relocate { id, x, y } => {
            w.relocate(id, x, y)?;
            Receipt::Relocated
        }
        Command::Uplift { id, x, y } => Receipt::Chartered(w.uplift(id, x, y)?),
        Command::DriveCalamity { id, dx, dy } => {
            w.drive_calamity(id, dx, dy)?;
            Receipt::Driven
        }
        Command::ReleaseCalamity { id } => {
            w.release_calamity(id)?;
            Receipt::Released
        }
        Command::CalamityBurst { id, dx, dy } => {
            Receipt::CalamityBurst(w.calamity_burst(id, dx, dy)?)
        }
        Command::AwakenGrove { id, x, y } => {
            w.awaken_field_grove(id, x, y)?;
            Receipt::GroveAwakened {
                id,
                vegetation_spent: crate::field_specimens::AWAKEN_VEGETATION_COST,
            }
        }
        Command::MagmaVent { x, y, brush } => {
            Receipt::MagmaVent(w.apply_magma_vent(x, y, brush.shape, brush.radius, brush.intensity)?)
        }
        Command::Summon { kind, x, y } => Receipt::Summoned(w.summon(kind, x, y)?),
        Command::Ward { id, x, y } => Receipt::Warded(w.ward(id, x, y)?),
        Command::Affliction { id, effect } => {
            w.cast_affliction(id, effect)?;
            Receipt::Affliction
        }
        Command::Terrain { x, y, tool } => {
            w.apply(Input { tick, x, y, tool })?;
            Receipt::Terrain
        }
        Command::Found { x, y, culture } => Receipt::Found(
            w.found(culture, x, y)
                .ok_or(JournalError::CommandRejected)?,
        ),
        Command::Spawn { x, y, kind } => Receipt::Spawn(w.spawn(kind, x, y)?),
        Command::Breed {
            x,
            y,
            parent_a,
            parent_b,
        } => Receipt::Breed(w.breed(parent_a, parent_b, x, y)?),
        Command::Age(age) => Receipt::Age(w.set_age(tick, age)?),
        Command::Trait {
            id,
            slot,
            value_permille,
        } => {
            w.edit_trait(id, slot, value_permille)?;
            Receipt::Trait
        }
        Command::LandCaravan {
            origin,
            destination,
        } => Receipt::LandCaravan(w.launch_caravan(origin, destination)?),
        Command::CancelLandCaravan(id) => {
            w.cancel_caravan(id)?;
            Receipt::LandCaravanCancelled
        }
        Command::Supply {
            origin,
            destination,
        } => {
            w.launch_supply(origin, destination)?;
            Receipt::Voyage
        }
        Command::Raid {
            origin,
            destination,
        } => {
            w.launch_raid(origin, destination)?;
            Receipt::Voyage
        }
        Command::NavalSiege {
            origin,
            destination,
        } => {
            w.launch_siege(origin, destination)?;
            Receipt::Voyage
        }
        Command::Voyage {
            origin,
            destination,
        } => {
            w.launch_voyage(origin, destination)?;
            Receipt::Voyage
        }
        Command::Power {
            x,
            y,
            power,
            direction,
            brush,
        } => {
            let input = PowerInput {
                tick,
                x,
                y,
                power,
                direction,
            };
            let receipt = if let Some(b) = brush {
                powers::apply_shaped(w, input, b.shape, b.radius, b.intensity)?
            } else {
                powers::apply(w, input)?
            };
            use crate::world_fx::FxKind as F;
            let fx = match power {
                Power::RainHalo | Power::QuenchHalo | Power::GuidingStream => F::Splash,
                Power::StormArc | Power::Starfall => F::Cinder,
                Power::SeedBlessing | Power::RimeVeil | Power::Mendstone => F::Rune,
                _ => F::Shock,
            };
            w.record_fx([x, y], fx, receipt.changed, None);
            Receipt::Power(receipt)
        }
    })
}

// The arrays below are ABJ1 wire definitions, not engine discriminants.
// Append-only. A pre-Watershed reader's checked lookup rejects index 6
// before it constructs a world or replays any player actions.
const PRESETS: [Preset; 14] = [
    Preset::Continents,
    Preset::Archipelago,
    Preset::Ring,
    Preset::BoxWorld,
    Preset::Wasteland,
    Preset::Custom,
    Preset::Watershed,
    // Worldforge v1. The recipe ID is part of the durable generator identity.
    Preset::ShatteredSeas,
    Preset::DrownedCrown,
    Preset::WanderingContinents,
    Preset::RiverKingdoms,
    Preset::RiftCoast,
    Preset::Emberlands,
    Preset::BlankCanvas,
];
const TOOLS: [Tool; 8] = [
    Tool::Raise,
    Tool::Lower,
    Tool::Rain,
    Tool::Quench,
    Tool::Ignite,
    Tool::Lava,
    Tool::Bloom,
    Tool::Blight,
];
const PAINT: [EntropyMaterial; 4] = [
    EntropyMaterial::Soil,
    EntropyMaterial::Stone,
    EntropyMaterial::Timber,
    EntropyMaterial::Sand,
];
// Keep 4 reserved for uplifted Lantern Kin. The direct Goblin command
// uses the culture discriminant 5 and is valid only under a Dominion owner.
fn founder(code: u8) -> Result<Culture, JournalError> {
    let culture = decode_enum(&Culture::PEOPLES, code)?;
    if !Culture::DOMINION.contains(&culture) {
        return Err(JournalError::InvalidRecord);
    }
    Ok(culture)
}
const KINDS: [Kind; 6] = [
    Kind::VerdantStag,
    Kind::LanternMycelith,
    Kind::AbyssShoal,
    Kind::CrystalGrazer,
    Kind::AetherDrift,
    Kind::GloomStalker,
];
const AGES: [Age; 10] = Age::ALL;
const CALAMITIES: [crate::calamities::CalamityKind; 2] = [
    crate::calamities::CalamityKind::Cindercoil,
    crate::calamities::CalamityKind::Flintskitter,
];
const POWERS: [Power; 14] = [
    Power::RaiseBench,
    Power::LowerBasin,
    Power::RainHalo,
    Power::QuenchHalo,
    Power::SeedBlessing,
    Power::StoneShelter,
    Power::GuidingStream,
    Power::Faultwake,
    Power::StormArc,
    Power::Starfall,
    Power::RimeVeil,
    Power::Dryspell,
    Power::Mendstone,
    Power::Thawtouch,
];
const DIRECTIONS: [Direction; 4] = [
    Direction::North,
    Direction::East,
    Direction::South,
    Direction::West,
];
const SHAPES: [BrushShape; 4] = [
    BrushShape::Point,
    BrushShape::Disk,
    BrushShape::Ring,
    BrushShape::Scatter,
];
const INTENSITIES: [Intensity; 3] = [Intensity::Gentle, Intensity::Steady, Intensity::Grand];

fn encode_enum<T: PartialEq>(table: &[T], value: T) -> u8 {
    table
        .iter()
        .position(|v| *v == value)
        .expect("known ABJ1 value") as u8
}
fn decode_enum<T: Copy>(table: &[T], code: u8) -> Result<T, JournalError> {
    table
        .get(usize::from(code))
        .copied()
        .ok_or(JournalError::InvalidRecord)
}

fn encode_entry(e: Entry) -> [u8; RECORD] {
    let mut out = [0u8; RECORD];
    out[..8].copy_from_slice(&e.tick.to_le_bytes());
    let (kind, x, y) = match e.command {
        Command::Siltweave(spec) => {
            out[13] = spec.radius;
            out[14] = encode_enum(&INTENSITIES, spec.intensity);
            (50, spec.x, spec.y)
        }
        Command::SetCivicExpansion(enabled) => {
            out[13] = u8::from(enabled);
            (49, 0, 0)
        }
        Command::LaunchMigrant { source, worker, x, y } => {
            out[16..20].copy_from_slice(&source.to_le_bytes());
            out[20..24].copy_from_slice(&worker.to_le_bytes());
            (47, x, y)
        }
        Command::RecallMigrant(id) => {
            out[16..20].copy_from_slice(&id.to_le_bytes());
            (48, 0, 0)
        }
        Command::AssignFarmhand(plot) => {
            out[16..24].copy_from_slice(&plot.to_le_bytes());
            (45, 0, 0)
        }
        Command::ClearFarmhand(town) => {
            out[16..20].copy_from_slice(&town.to_le_bytes());
            (46, 0, 0)
        }
        Command::Wardglint(r) => {
            out[16..20].copy_from_slice(&r.town.to_le_bytes());
            out[20..24].copy_from_slice(&r.defender.to_le_bytes());
            out[24..28].copy_from_slice(&r.hostile.to_le_bytes());
            (44, 0, 0)
        }
        Command::LandCaravan {
            origin,
            destination,
        } => {
            out[16..20].copy_from_slice(&origin.to_le_bytes());
            out[20..24].copy_from_slice(&destination.to_le_bytes());
            (38, 0, 0)
        }
        Command::CancelLandCaravan(id) => {
            out[16..20].copy_from_slice(&id.to_le_bytes());
            (39, 0, 0)
        }
        Command::Fortify(town) => {
            out[16..20].copy_from_slice(&town.to_le_bytes());
            (32, 0, 0)
        }
        Command::PlantCrop { town, x, y } => {
            out[16..20].copy_from_slice(&town.to_le_bytes());
            (33, x, y)
        }
        Command::HarvestCrop(id) => {
            out[16..24].copy_from_slice(&id.to_le_bytes());
            (34, 0, 0)
        }
        Command::SendSettlers { x, y, culture } => {
            out[13] = culture as u8;
            (30, x, y)
        }
        Command::CancelSettlers { id } => {
            out[16..24].copy_from_slice(&id.to_le_bytes());
            (31, 0, 0)
        }
        Command::BuildFootbridge(spec) => {
            out[13] = match spec.axis {
                crate::footbridges::BridgeAxis::EastWest => 0,
                crate::footbridges::BridgeAxis::NorthSouth => 1,
            };
            out[16..20].copy_from_slice(&spec.town.to_le_bytes());
            (41, spec.wet.0, spec.wet.1)
        }
        Command::BridgeCaravan {
            origin,
            destination,
            bridge,
        } => {
            out[13] = bridge as u8;
            out[16..20].copy_from_slice(&origin.to_le_bytes());
            out[20..24].copy_from_slice(&destination.to_le_bytes());
            (42, 0, 0)
        }
        Command::StarfallScatter { x, y, brush } => {
            out[13] = encode_enum(&SHAPES, brush.shape);
            out[14] = brush.radius;
            out[15] = encode_enum(&INTENSITIES, brush.intensity);
            (43, x, y)
        }
        Command::Tornado(spec) => {
            out[13] = encode_enum(&DIRECTIONS, spec.direction);
            out[14] = spec.spin as u8;
            out[15] = spec.radius;
            out[16] = spec.steps;
            (40, spec.center.0, spec.center.1)
        }
        Command::Skyfront(spec) => {
            out[13] = spec.kind as u8;
            out[14] = encode_enum(&DIRECTIONS, spec.direction);
            out[15] = spec.half_width;
            out[16] = spec.steps;
            (37, spec.x, spec.y)
        }
        Command::Tide(spec) => {
            out[13] = encode_enum(&DIRECTIONS, spec.direction);
            out[14] = spec.half_width;
            out[15] = spec.reach;
            out[16] = encode_enum(&INTENSITIES, spec.intensity);
            (29, spec.x, spec.y)
        }
        Command::DeploySpecimen {
            x,
            y,
            entry,
            stage,
            design,
        } => {
            out[13] = entry.kingdom as u8;
            out[14] = entry.plan as u8;
            out[15] = stage as u8;
            out[16..20].copy_from_slice(&design.to_le_bytes());
            (28, x, y)
        }
        Command::Aethermire { x, y } => (27, x, y),
        Command::ShepherdPull { x, y } => (25, x, y),
        Command::RuneOfChance { x, y } => (26, x, y),
        Command::Biome { x, y, profile } => {
            out[13] = profile as u8;
            (23, x, y)
        }
        Command::Gale { x, y, radius, spin } => {
            out[13] = radius;
            out[14] = spin as u8;
            (22, x, y)
        }
        Command::SpawnExotic { recipe, x, y } => {
            out[13] = recipe as u8;
            (19, x, y)
        }
        Command::SeedRunes {
            origin: [x, y],
            size: [w, h],
            rule,
            stamp,
        } => {
            out[13] = rule as u8;
            out[14] = w;
            out[15] = h;
            use crate::runic_patterns::Stamp;
            out[16] = match stamp {
                Stamp::Blinker => 0,
                Stamp::Block => 1,
                Stamp::Cross => 2,
                Stamp::Scatter {
                    seed,
                    density_permille,
                } => {
                    out[17..25].copy_from_slice(&seed.to_le_bytes());
                    out[25..27].copy_from_slice(&density_permille.to_le_bytes());
                    3
                }
            };
            (20, x, y)
        }
        Command::ClearRunes => (21, 0, 0),
        Command::Import { x, y, .. } => (IMPORT_TAG, x, y),
        Command::Decree { a, b, kind } => {
            out[13] = kind as u8;
            out[16..20].copy_from_slice(&a.to_le_bytes());
            out[20..24].copy_from_slice(&b.to_le_bytes());
            (17, 0, 0)
        }
        Command::Populate { requested } => {
            out[16..18].copy_from_slice(&requested.to_le_bytes());
            (15, 0, 0)
        }
        Command::PopulationLod { rx, ry, lod } => {
            out[13] = rx;
            out[14] = ry;
            out[15] = lod as u8;
            (16, 0, 0)
        }
        Command::Relocate { id, x, y } => {
            out[16..24].copy_from_slice(&id.to_le_bytes());
            (13, x, y)
        }
        Command::Uplift { id, x, y } => {
            out[16..24].copy_from_slice(&id.to_le_bytes());
            (14, x, y)
        }
        Command::DriveCalamity { id, dx, dy } => {
            out[13] = dx as u8;
            out[14] = dy as u8;
            out[16..20].copy_from_slice(&id.to_le_bytes());
            (11, 0, 0)
        }
        Command::ReleaseCalamity { id } => {
            out[16..20].copy_from_slice(&id.to_le_bytes());
            (12, 0, 0)
        }
        Command::CalamityBurst { id, dx, dy } => {
            out[13] = dx as u8;
            out[14] = dy as u8;
            out[16..20].copy_from_slice(&id.to_le_bytes());
            (52, 0, 0)
        }
        Command::AwakenGrove { id, x, y } => {
            out[16..24].copy_from_slice(&id.to_le_bytes());
            (54, x, y)
        }
        Command::MagmaVent { x, y, brush } => {
            out[13] = encode_enum(&SHAPES, brush.shape);
            out[14] = brush.radius;
            out[15] = encode_enum(&INTENSITIES, brush.intensity);
            (53, x, y)
        }
        Command::Terrain { x, y, tool } => {
            match tool {
                Tool::Paint(mat) => {
                    out[13] = 8;
                    out[14] = encode_enum(&PAINT, mat);
                }
                _ => {
                    out[13] = encode_enum(&TOOLS, tool);
                }
            }
            (0, x, y)
        }
        Command::Found { x, y, culture } => {
            out[13] = culture as u8;
            (1, x, y)
        }
        Command::Spawn { x, y, kind } => {
            out[13] = encode_enum(&KINDS, kind);
            (2, x, y)
        }
        Command::Breed {
            x,
            y,
            parent_a,
            parent_b,
        } => {
            out[16..24].copy_from_slice(&parent_a.to_le_bytes());
            out[24..32].copy_from_slice(&parent_b.to_le_bytes());
            (3, x, y)
        }
        Command::Age(age) => {
            out[13] = encode_enum(&AGES, age);
            (4, 0, 0)
        }
        Command::Power {
            x,
            y,
            power,
            direction,
            brush,
        } => {
            out[13] = encode_enum(&POWERS, power);
            out[14] = encode_enum(&DIRECTIONS, direction);
            if let Some(b) = brush {
                out[15] = 1 + encode_enum(&SHAPES, b.shape);
                out[16] = b.radius;
                out[17] = encode_enum(&INTENSITIES, b.intensity);
            }
            (5, x, y)
        }
        Command::Trait {
            id,
            slot,
            value_permille,
        } => {
            out[13] = slot;
            out[14..16].copy_from_slice(&value_permille.to_le_bytes());
            out[16..24].copy_from_slice(&id.to_le_bytes());
            (6, 0, 0)
        }
        Command::AgeCycle(enabled) => {
            out[13] = u8::from(enabled);
            (36, 0, 0)
        }
        Command::Supply {
            origin,
            destination,
        } => {
            out[16..20].copy_from_slice(&origin.to_le_bytes());
            out[20..24].copy_from_slice(&destination.to_le_bytes());
            (35, 0, 0)
        }
        Command::Raid {
            origin,
            destination,
        } => {
            out[16..20].copy_from_slice(&origin.to_le_bytes());
            out[20..24].copy_from_slice(&destination.to_le_bytes());
            (24, 0, 0)
        }
        Command::NavalSiege {
            origin,
            destination,
        } => {
            out[16..20].copy_from_slice(&origin.to_le_bytes());
            out[20..24].copy_from_slice(&destination.to_le_bytes());
            (51, 0, 0)
        }
        Command::Voyage {
            origin,
            destination,
        } => {
            out[16..20].copy_from_slice(&origin.to_le_bytes());
            out[20..24].copy_from_slice(&destination.to_le_bytes());
            (7, 0, 0)
        }
        Command::Summon { kind, x, y } => {
            out[13] = encode_enum(&CALAMITIES, kind);
            (8, x, y)
        }
        Command::Ward { id, x, y } => {
            out[16..20].copy_from_slice(&id.to_le_bytes());
            (9, x, y)
        }
        Command::Affliction { id, effect } => {
            out[13] = effect as u8;
            out[16..24].copy_from_slice(&id.to_le_bytes());
            (10, 0, 0)
        }
    };
    out[8] = kind;
    out[9..11].copy_from_slice(&x.to_le_bytes());
    out[11..13].copy_from_slice(&y.to_le_bytes());
    out
}

fn decode_entry(bytes: &[u8]) -> Result<Entry, JournalError> {
    let (x, y) = (u16_at(bytes, 9), u16_at(bytes, 11));
    let command = match bytes[8] {
        0 => Command::Terrain {
            x,
            y,
            tool: if bytes[13] == 8 {
                Tool::Paint(decode_enum(&PAINT, bytes[14])?)
            } else {
                decode_enum(&TOOLS, bytes[13])?
            },
        },
        1 => Command::Found {
            x,
            y,
            culture: founder(bytes[13])?,
        },
        2 => Command::Spawn {
            x,
            y,
            kind: decode_enum(&KINDS, bytes[13])?,
        },
        3 => Command::Breed {
            x,
            y,
            parent_a: u64_at(bytes, 16),
            parent_b: u64_at(bytes, 24),
        },
        4 => Command::Age(decode_enum(&AGES, bytes[13])?),
        5 => Command::Power {
            x,
            y,
            power: decode_enum(&POWERS, bytes[13])?,
            direction: decode_enum(&DIRECTIONS, bytes[14])?,
            brush: if bytes[15] == 0 {
                None
            } else {
                Some(Brush {
                    shape: decode_enum(&SHAPES, bytes[15] - 1)?,
                    radius: bytes[16],
                    intensity: decode_enum(&INTENSITIES, bytes[17])?,
                })
            },
        },
        6 => Command::Trait {
            id: u64_at(bytes, 16),
            slot: bytes[13],
            value_permille: u16_at(bytes, 14),
        },
        38 => Command::LandCaravan {
            origin: u32_at(bytes, 16),
            destination: u32_at(bytes, 20),
        },
        43 => Command::StarfallScatter {
            x,
            y,
            brush: Brush {
                shape: decode_enum(&SHAPES, bytes[13])?,
                radius: bytes[14],
                intensity: decode_enum(&INTENSITIES, bytes[15])?,
            },
        },
        41 => Command::BuildFootbridge(crate::footbridges::BridgeSpec {
            wet: (x, y),
            town: u32_at(bytes, 16),
            axis: match bytes[13] {
                0 => crate::footbridges::BridgeAxis::EastWest,
                1 => crate::footbridges::BridgeAxis::NorthSouth,
                _ => return Err(JournalError::InvalidRecord),
            },
        }),
        45 => Command::AssignFarmhand(u64_at(bytes, 16)),
        46 => Command::ClearFarmhand(u32_at(bytes, 16)),
        47 => Command::LaunchMigrant {
            source: u32_at(bytes, 16),
            worker: u32_at(bytes, 20),
            x,
            y,
        },
        48 => Command::RecallMigrant(u32_at(bytes, 16)),
        50 => Command::Siltweave(crate::siltweave::SiltweaveSpec {
            x,
            y,
            radius: bytes[13],
            intensity: decode_enum(&INTENSITIES, bytes[14])?,
        }),
        52 => Command::CalamityBurst {
            id: u32_at(bytes, 16),
            dx: bytes[13] as i8,
            dy: bytes[14] as i8,
        },
        54 => Command::AwakenGrove { id: u64_at(bytes, 16), x, y },
        53 => Command::MagmaVent {
            x,
            y,
            brush: Brush {
                shape: decode_enum(&SHAPES, bytes[13])?,
                radius: bytes[14],
                intensity: decode_enum(&INTENSITIES, bytes[15])?,
            },
        },
        49 => Command::SetCivicExpansion(match bytes[13] {
            0 => false,
            1 => true,
            _ => return Err(JournalError::InvalidRecord),
        }),
        44 => Command::Wardglint(crate::wardglint::Request {
            town: u32_at(bytes, 16),
            defender: u32_at(bytes, 20),
            hostile: u32_at(bytes, 24),
        }),
        42 => Command::BridgeCaravan {
            bridge: u32::from(bytes[13]),
            origin: u32_at(bytes, 16),
            destination: u32_at(bytes, 20),
        },
        40 => Command::Tornado(crate::tornadoes::StormSpec {
            center: (x, y),
            direction: decode_enum(&DIRECTIONS, bytes[13])?,
            spin: match bytes[14] {
                0 => crate::gales::Spin::Clockwise,
                1 => crate::gales::Spin::CounterClockwise,
                _ => return Err(JournalError::InvalidRecord),
            },
            radius: bytes[15],
            steps: bytes[16],
        }),
        39 => Command::CancelLandCaravan(u32_at(bytes, 16)),
        37 => Command::Skyfront(crate::skyfronts::FrontSpec {
            x,
            y,
            kind: match bytes[13] {
                0 => crate::skyfronts::FrontKind::Rain,
                1 => crate::skyfronts::FrontKind::Snow,
                _ => return Err(JournalError::InvalidRecord),
            },
            direction: decode_enum(&DIRECTIONS, bytes[14])?,
            half_width: bytes[15],
            steps: bytes[16],
        }),
        36 => Command::AgeCycle(match bytes[13] {
            0 => false,
            1 => true,
            _ => return Err(JournalError::InvalidRecord),
        }),
        35 => Command::Supply {
            origin: u32_at(bytes, 16),
            destination: u32_at(bytes, 20),
        },
        24 => Command::Raid {
            origin: u32_at(bytes, 16),
            destination: u32_at(bytes, 20),
        },
        51 => Command::NavalSiege {
            origin: u32_at(bytes, 16),
            destination: u32_at(bytes, 20),
        },
        7 => Command::Voyage {
            origin: u32_at(bytes, 16),
            destination: u32_at(bytes, 20),
        },
        8 => Command::Summon {
            kind: decode_enum(&CALAMITIES, bytes[13])?,
            x,
            y,
        },
        9 => Command::Ward {
            id: u32_at(bytes, 16),
            x,
            y,
        },
        10 => Command::Affliction {
            id: u64_at(bytes, 16),
            effect: crate::bestiary::AfflictionEffect::from_byte(bytes[13])
                .ok_or(JournalError::InvalidRecord)?,
        },
        11 => Command::DriveCalamity {
            id: u32_at(bytes, 16),
            dx: bytes[13] as i8,
            dy: bytes[14] as i8,
        },
        12 => Command::ReleaseCalamity {
            id: u32_at(bytes, 16),
        },
        13 => Command::Relocate {
            id: u64_at(bytes, 16),
            x,
            y,
        },
        14 => Command::Uplift {
            id: u64_at(bytes, 16),
            x,
            y,
        },
        15 => Command::Populate {
            requested: u16_at(bytes, 16),
        },
        16 => Command::PopulationLod {
            rx: bytes[13],
            ry: bytes[14],
            lod: match bytes[15] {
                0 => crate::population::Lod::Dormant,
                1 => crate::population::Lod::Broad,
                2 => crate::population::Lod::Local,
                3 => crate::population::Lod::Detail,
                _ => return Err(JournalError::InvalidRecord),
            },
        },
        17 => Command::Decree {
            a: u32_at(bytes, 16),
            b: u32_at(bytes, 20),
            kind: match bytes[13] {
                0 => crate::civilizations::Decree::Truce,
                1 => crate::civilizations::Decree::Alliance,
                2 => crate::civilizations::Decree::Dissolve,
                _ => return Err(JournalError::InvalidRecord),
            },
        },
        19 => Command::SpawnExotic {
            recipe: crate::exotics::Recipe::from_byte(bytes[13])
                .ok_or(JournalError::InvalidRecord)?,
            x,
            y,
        },
        20 => {
            use crate::runic_patterns::{Rule, Stamp};
            let rule = match bytes[13] {
                1 => Rule::Life,
                2 => Rule::Parity,
                _ => return Err(JournalError::InvalidRecord),
            };
            let stamp = match bytes[16] {
                0 => Stamp::Blinker,
                1 => Stamp::Block,
                2 => Stamp::Cross,
                3 => Stamp::Scatter {
                    seed: u64_at(bytes, 17),
                    density_permille: u16_at(bytes, 25),
                },
                _ => return Err(JournalError::InvalidRecord),
            };
            Command::SeedRunes {
                origin: [x, y],
                size: [bytes[14], bytes[15]],
                rule,
                stamp,
            }
        }
        21 => Command::ClearRunes,
        22 => Command::Gale {
            x,
            y,
            radius: bytes[13],
            spin: match bytes[14] {
                0 => crate::gales::Spin::Clockwise,
                1 => crate::gales::Spin::CounterClockwise,
                _ => return Err(JournalError::InvalidRecord),
            },
        },
        32 => Command::Fortify(u32_at(bytes, 16)),
        33 => Command::PlantCrop {
            town: u32_at(bytes, 16),
            x,
            y,
        },
        34 => Command::HarvestCrop(u64_at(bytes, 16)),
        30 => Command::SendSettlers {
            x,
            y,
            culture: founder(bytes[13])?,
        },
        31 => Command::CancelSettlers {
            id: u64_at(bytes, 16),
        },
        29 => Command::Tide(crate::tide_call::TideSpec {
            x,
            y,
            direction: decode_enum(&DIRECTIONS, bytes[13])?,
            half_width: bytes[14],
            reach: bytes[15],
            intensity: decode_enum(&INTENSITIES, bytes[16])?,
        }),
        28 => Command::DeploySpecimen {
            x,
            y,
            entry: crate::specimen_studio::CatalogEntry::from_codes(bytes[13], bytes[14])
                .ok_or(JournalError::InvalidRecord)?,
            stage: eidolith_ethelia::blueprint::DevelopmentalStage::try_from_u8(bytes[15])
                .ok_or(JournalError::InvalidRecord)?,
            design: u32_at(bytes, 16),
        },
        27 => Command::Aethermire { x, y },
        25 => Command::ShepherdPull { x, y },
        26 => Command::RuneOfChance { x, y },
        23 => Command::Biome {
            x,
            y,
            profile: crate::biome_brush::Profile::from_wire(bytes[13])
                .ok_or(JournalError::InvalidRecord)?,
        },
        _ => return Err(JournalError::InvalidRecord),
    };
    let e = Entry {
        tick: u64_at(bytes, 0),
        command,
    };
    if encode_entry(e) != bytes {
        return Err(JournalError::InvalidRecord);
    }
    Ok(e)
}
fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes(b[i..i + 2].try_into().expect("bounded input"))
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().expect("bounded input"))
}
fn u64_at(b: &[u8], i: usize) -> u64 {
    u64::from_le_bytes(b[i..i + 8].try_into().expect("bounded input"))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn repair_crc(b: &mut [u8]) {
        let end = b.len() - 4;
        let crc = crc32_ieee(&b[..end]);
        b[end..].copy_from_slice(&crc.to_le_bytes());
    }

    #[test]
    fn awakening_record_has_conditional_abj9_and_fails_closed_on_old_or_unknown_headers() {
        let mut journal =
            Journal::new_with_ruleset(4507, Preset::BoxWorld, 32, crate::Ruleset::V020).unwrap();
        let prior = journal.encode();
        assert_eq!(&prior[..4], b"ABJ8");
        let cmd = Command::AwakenGrove {
            id: 0x4653_0000_0000_0001,
            x: 12,
            y: 4,
        };
        journal.entries.push(Entry { tick: 0, command: cmd });
        let bytes = journal.encode();
        assert_eq!(&bytes[..4], b"ABJ9");
        assert_eq!(bytes.len(), prior.len() + RECORD);
        assert_eq!(bytes[15], 1);
        assert_eq!(bytes[HEADER + 8], 54);
        assert_eq!(&bytes[HEADER + 9..HEADER + 13], &[12, 0, 4, 0]);
        assert_eq!(u64_at(&bytes, HEADER + 16), 0x4653_0000_0000_0001);
        assert_eq!(Journal::decode(&bytes).unwrap().encode(), bytes);
        // Structural record is valid, but its exact actor was never founded.
        assert!(Journal::reopen(&bytes).is_err());
        for (at, value) in [(3, b'8'), (3, b'A'), (15, 0), (HEADER + 13, 1), (HEADER + 24, 1)] {
            let mut altered = bytes.clone();
            altered[at] = value;
            repair_crc(&mut altered);
            assert!(Journal::decode(&altered).is_err());
        }
        let mut empty_v9 = prior.clone();
        empty_v9[3] = b'9';
        repair_crc(&mut empty_v9);
        assert!(Journal::decode(&empty_v9).is_err());
        assert_eq!(Journal::decode(&prior).unwrap().encode(), prior);
    }

    #[test]
    fn combined_three_new_opcodes_share_only_the_explicit_v020_envelope() {
        // Structural cross-branch gate only. Separate public M3/M4 tests
        // prove actual action admission, payment, and native replay.
        let commands = [
            Command::NavalSiege { origin: 1, destination: 2 },
            Command::CalamityBurst { id: 1, dx: 1, dy: 0 },
            Command::MagmaVent {
                x: 5,
                y: 5,
                brush: Brush {
                    shape: BrushShape::Disk,
                    radius: 1,
                    intensity: Intensity::Steady,
                },
            },
        ];
        let mut j = Journal::new_with_ruleset(4, Preset::BoxWorld, 32, crate::Ruleset::V020).unwrap();
        let empty = j.encode();
        assert_eq!(&empty[..4], b"ABJ8");
        assert_eq!(empty[15], 1);
        assert_eq!(Journal::decode(&empty).unwrap().ruleset(), crate::Ruleset::V020);
        let (_, fresh) = Journal::reopen(&empty).unwrap();
        assert!(crate::staged_world_checkpoint::capture_staged_world(&fresh).is_err());
        assert!(crate::local_checkpoint_payload::reopen_local_payload(&empty, &[0; 12], |_, _| true).is_err());

        j.entries.extend(commands.map(|command| Entry { tick: 0, command }));
        let raw = j.encode();
        assert_eq!(raw[HEADER + 8], 51);
        assert_eq!(raw[HEADER + RECORD + 8], 52);
        assert_eq!(raw[HEADER + 2 * RECORD + 8], 53);
        let decoded = Journal::decode(&raw).unwrap();
        assert_eq!(raw, decoded.encode());
        assert!(decoded.entries.iter().map(|e| e.command).eq(commands));

        // Even with repaired checksums these cannot be decoded as legacy
        // commands, nor select legacy simulation under an ABJ8 header.
        let mut wrong_ruleset = raw.clone();
        wrong_ruleset[15] = 0;
        repair_crc(&mut wrong_ruleset);
        assert!(Journal::decode(&wrong_ruleset).is_err());
        let mut downgraded = raw;
        downgraded[3] = b'7';
        downgraded[15] = 0;
        repair_crc(&mut downgraded);
        assert!(Journal::decode(&downgraded).is_err());
        let legacy = Journal::new(4, Preset::BoxWorld, 32).unwrap().encode();
        assert_eq!(&legacy[..4], b"ABJ1");
        assert_eq!(legacy[15], 0);
    }

    #[test]
    fn replay_limit_is_reported_without_mutating_or_promoting_a_larger_world() {
        let a = Journal::new(1, Preset::BoxWorld, 64).unwrap();
        let b = Journal::new(1, Preset::BoxWorld, 128).unwrap();
        assert_eq!(a.replay_ticks_remaining(), 16_384);
        assert_eq!(b.replay_ticks_remaining(), 4_096);
        assert!(Journal::new(1, Preset::BoxWorld, 256).is_err());
        let raw = a.encode();
        let (_, reopened) = Journal::reopen(&raw).unwrap();
        assert_eq!(reopened.tick(), 0);
    }

    #[test]
    fn mixed_accepted_history_reopens_and_advances_exactly() {
        let (seed, preset, side) = (9181, Preset::Continents, 32);
        let mut j = Journal::new(seed, preset, side).unwrap();
        let mut w = World::new(seed, preset, side).unwrap();
        let (x, y) = (1..side - 1)
            .flat_map(|y| (1..side - 1).map(move |x| (x, y)))
            .find(|&(x, y)| {
                if x / 16 != (x + 1) / 16 || y / 16 != (y + 1) / 16 {
                    return false;
                }
                [(x, y), (x + 1, y), (x, y + 1)].into_iter().all(|(x, y)| {
                    let c = w.cell(x, y).unwrap();
                    Kind::AetherDrift.suitable(c) && c.water_mu <= 32
                })
            })
            .unwrap();
        let a = match j
            .commit(
                &mut w,
                Command::Spawn {
                    x,
                    y,
                    kind: Kind::AetherDrift,
                },
            )
            .unwrap()
        {
            Receipt::Spawn(id) => id,
            _ => panic!("unexpected receipt"),
        };
        let b = match j
            .commit(
                &mut w,
                Command::Spawn {
                    x: x + 1,
                    y,
                    kind: Kind::AetherDrift,
                },
            )
            .unwrap()
        {
            Receipt::Spawn(id) => id,
            _ => panic!("unexpected receipt"),
        };
        assert!(matches!(
            j.commit(
                &mut w,
                Command::Breed {
                    x,
                    y: y + 1,
                    parent_a: a,
                    parent_b: b
                }
            )
            .unwrap(),
            Receipt::Breed(_)
        ));
        assert_eq!(
            j.commit(
                &mut w,
                Command::Trait {
                    id: a,
                    slot: 1,
                    value_permille: 845,
                }
            )
            .unwrap(),
            Receipt::Trait
        );
        assert!(matches!(
            j.commit(
                &mut w,
                Command::Found {
                    x,
                    y,
                    culture: Culture::Dawnfolk
                }
            )
            .unwrap(),
            Receipt::Found(_)
        ));
        j.commit(
            &mut w,
            Command::Terrain {
                x,
                y,
                tool: Tool::Paint(EntropyMaterial::Timber),
            },
        )
        .unwrap();
        for _ in 0..3 {
            j.advance(&mut w).unwrap();
        }
        assert_eq!(
            j.commit(&mut w, Command::Age(Age::Veilrain)).unwrap(),
            Receipt::Age(true)
        );
        assert!(matches!(
            j.commit(
                &mut w,
                Command::Power {
                    x,
                    y,
                    power: Power::Dryspell,
                    direction: Direction::East,
                    brush: Some(Brush {
                        shape: BrushShape::Scatter,
                        radius: 3,
                        intensity: Intensity::Grand
                    })
                }
            )
            .unwrap(),
            Receipt::Power(_)
        ));
        j.commit(
            &mut w,
            Command::Power {
                x,
                y,
                power: Power::RaiseBench,
                direction: Direction::North,
                brush: None,
            },
        )
        .unwrap();
        j.commit(
            &mut w,
            Command::Terrain {
                x,
                y,
                tool: Tool::Rain,
            },
        )
        .unwrap();
        for _ in 0..4 {
            j.advance(&mut w).unwrap();
        }
        j.commit(
            &mut w,
            Command::Terrain {
                x,
                y,
                tool: Tool::Lower,
            },
        )
        .unwrap();
        let before_rejected = j.encode();
        assert!(j
            .commit(
                &mut w,
                Command::Voyage {
                    origin: 1,
                    destination: 2
                }
            )
            .is_err());
        assert_eq!(j.encode(), before_rejected);
        let before = j.encode();
        let (mut resumed_j, mut resumed) = Journal::reopen(&before).unwrap();
        assert_eq!(before, resumed_j.encode());
        assert!(resumed.take_sound_events().is_empty());
        assert_eq!(
            w.canonical_bytes().unwrap(),
            resumed.canonical_bytes().unwrap()
        );
        j.advance(&mut w).unwrap();
        resumed_j.advance(&mut resumed).unwrap();
        assert_eq!(
            w.canonical_bytes().unwrap(),
            resumed.canonical_bytes().unwrap()
        );
        assert_eq!(j.encode(), resumed_j.encode());
    }

    #[test]
    fn malformed_history_is_rejected_before_install() {
        let mut j = Journal::new(9, Preset::Archipelago, 16).unwrap();
        let mut w = World::new(9, Preset::Archipelago, 16).unwrap();
        j.commit(
            &mut w,
            Command::Terrain {
                x: 1,
                y: 1,
                tool: Tool::Raise,
            },
        )
        .unwrap();
        j.advance(&mut w).unwrap();
        j.commit(&mut w, Command::Age(Age::Frostveil)).unwrap();
        let canonical = j.encode();
        assert_eq!(
            Journal::describe(&canonical).unwrap(),
            JournalDescriptor {
                seed: 9,
                preset: Preset::Archipelago,
                side: 16,
                terminal_tick: 1,
                actions: 2,
            }
        );
        for n in 0..canonical.len() {
            assert!(Journal::reopen(&canonical[..n]).is_err());
            assert!(Journal::describe(&canonical[..n]).is_err());
        }
        let mut corrupt = canonical.clone();
        corrupt[HEADER + 13] ^= 1;
        assert!(matches!(
            Journal::reopen(&corrupt),
            Err(JournalError::Checksum)
        ));
        assert!(matches!(
            Journal::describe(&corrupt),
            Err(JournalError::Checksum)
        ));
        for (index, value) in [
            (15, 1),
            (HEADER + 8, 255),
            (HEADER + 31, 1),
            (HEADER + 9, 200),
        ] {
            let mut b = canonical.clone();
            b[index] = value;
            repair_crc(&mut b);
            assert!(Journal::reopen(&b).is_err(), "accepted bad byte {index}");
            assert!(
                Journal::describe(&b).is_err(),
                "descriptor accepted bad byte {index}"
            );
        }
        let mut b = canonical.clone();
        b[HEADER + RECORD] = 2;
        repair_crc(&mut b);
        assert!(matches!(
            Journal::reopen(&b),
            Err(JournalError::InvalidRecord)
        ));
        let mut b = canonical.clone();
        b[24..28].copy_from_slice(&(u32::MAX).to_le_bytes());
        repair_crc(&mut b);
        assert!(matches!(Journal::reopen(&b), Err(JournalError::Limit)));
        let mut b = canonical.clone();
        b[16..24].copy_from_slice(&(u64::MAX).to_le_bytes());
        repair_crc(&mut b);
        assert!(matches!(Journal::reopen(&b), Err(JournalError::Limit)));
        let mut b = canonical.clone();
        b[HEADER + 8] = 3;
        b[HEADER + 13] = 0;
        b[HEADER + 16..HEADER + 24].copy_from_slice(&1u64.to_le_bytes());
        b[HEADER + 24..HEADER + 32].copy_from_slice(&2u64.to_le_bytes());
        repair_crc(&mut b);
        assert!(matches!(
            Journal::reopen(&b),
            Err(JournalError::Bestiary(_))
        ));
        // The forged unknown actor IDs are structurally valid. The
        // descriptor must not claim the simulation could fulfill them.
        assert_eq!(
            Journal::describe(&b).unwrap(),
            Journal::describe(&canonical).unwrap()
        );

        assert_eq!(j.encode(), canonical);
    }

    #[test]
    fn extended_records_validate_and_keep_old_wire_tags() {
        for (command, opcode) in [
            (
                Command::Trait {
                    id: u64::MAX,
                    slot: 2,
                    value_permille: 1000,
                },
                6,
            ),
            (
                Command::Voyage {
                    origin: 0xABCD_1938,
                    destination: 0x3C02_FFFF,
                },
                7,
            ),
            (Command::Age(Age::Frostveil), 4),
            (
                Command::Raid {
                    origin: 412,
                    destination: 805,
                },
                24,
            ),
        ] {
            let e = Entry { tick: 88, command };
            let bytes = encode_entry(e);
            assert_eq!(bytes[8], opcode);
            assert_eq!(decode_entry(&bytes).unwrap(), e);
            check_command(e.command, 16).unwrap();
            let mut bad = bytes;
            bad[31] = 1;
            assert!(matches!(
                decode_entry(&bad),
                Err(JournalError::InvalidRecord)
            ));
        }
        for command in [
            Command::Raid {
                origin: 101,
                destination: 101,
            },
            Command::Trait {
                id: 0,
                slot: 0,
                value_permille: 0,
            },
            Command::Trait {
                id: 1,
                slot: 8,
                value_permille: 0,
            },
            Command::Trait {
                id: 1,
                slot: 2,
                value_permille: 1001,
            },
            Command::Voyage {
                origin: 0,
                destination: 1,
            },
            Command::Voyage {
                origin: 1,
                destination: 0,
            },
            Command::Voyage {
                origin: 1,
                destination: 1,
            },
        ] {
            assert!(matches!(
                check_command(command, 16),
                Err(JournalError::InvalidRecord)
            ));
        }
    }

    #[test]
    fn portable_import_replays_and_malformed_payloads_do_not_install() {
        let (seed, preset, side) = (9181, Preset::Continents, 32);
        let kind = Kind::AetherDrift;
        let mut donor = World::new(9182, preset, side).unwrap();
        let site = |w: &World| {
            (1..side - 1)
                .flat_map(|y| (1..side - 1).map(move |x| (x, y)))
                .find(|&(x, y)| {
                    let c = w.cell(x, y).unwrap();
                    kind.suitable(c) && c.water_mu <= 32
                })
                .unwrap()
        };
        let (x, y) = site(&donor);
        let donor_id = donor.spawn(kind, x, y).unwrap();
        let original = &donor.bestiary().get(donor_id).unwrap().organism().blueprint;
        let card = crate::trait_cards::TraitCard::from_blueprint(original)
            .unwrap()
            .export_eth1();

        let mut j = Journal::new(seed, preset, side).unwrap();
        let mut w = World::new(seed, preset, side).unwrap();
        let (x, y) = site(&w);
        let a = Command::Age(Age::Veilrain);
        j.commit(&mut w, a).unwrap();
        let old = j.encode();
        assert_eq!(&old[..4], b"ABJ1");
        assert_eq!(old.len(), HEADER + RECORD + CHECKSUM);
        assert_eq!(Journal::reopen(&old).unwrap().0.encode(), old);
        assert_eq!(
            Journal::describe(&old).unwrap(),
            JournalDescriptor {
                seed,
                preset,
                side,
                terminal_tick: 0,
                actions: 1
            }
        );
        let mut bad = card;
        bad[0] ^= 1;
        let before = w.canonical_bytes().unwrap();
        assert!(matches!(
            j.commit(&mut w, Command::Import { x, y, card: bad }),
            Err(JournalError::InvalidRecord)
        ));
        assert_eq!(j.encode(), old);
        assert_eq!(w.canonical_bytes().unwrap(), before);

        let result = j.commit(&mut w, Command::Import { x, y, card }).unwrap();
        let Receipt::Imported(id) = result else {
            panic!("wrong receipt")
        };
        assert_eq!(
            &w.bestiary().get(id).unwrap().organism().blueprint,
            original
        );
        let immediately_after = w.canonical_bytes().unwrap();
        let journal_after = j.encode();
        assert!(j.commit(&mut w, Command::Import { x, y, card }).is_err());
        assert_eq!(w.canonical_bytes().unwrap(), immediately_after);
        assert_eq!(j.encode(), journal_after);

        j.advance(&mut w).unwrap();
        j.commit(
            &mut w,
            Command::Terrain {
                x,
                y,
                tool: Tool::Rain,
            },
        )
        .unwrap();
        let bytes = j.encode();
        assert_eq!(
            Journal::describe(&bytes).unwrap(),
            JournalDescriptor {
                seed,
                preset,
                side,
                terminal_tick: 1,
                actions: 3
            }
        );
        let (parsed, described) = Journal::parse_for_local_cache(&bytes).unwrap();
        assert_eq!(described, Journal::describe(&bytes).unwrap());
        assert_eq!(parsed.encode(), bytes);
        let import_head = HEADER + RECORD;
        let payload = import_head + RECORD;
        assert_eq!(&bytes[..4], b"ABJ2");
        assert_eq!(&bytes[HEADER..import_head], &old[HEADER..HEADER + RECORD]);
        assert_eq!(bytes[import_head + 8], IMPORT_TAG);
        assert_eq!(&bytes[payload..payload + CARD_BYTES], &card);
        let (mut reopened, mut replay) = Journal::reopen(&bytes).unwrap();
        assert_eq!(reopened.encode(), bytes);
        assert_eq!(
            w.canonical_bytes().unwrap(),
            replay.canonical_bytes().unwrap()
        );
        j.advance(&mut w).unwrap();
        reopened.advance(&mut replay).unwrap();
        assert_eq!(j.encode(), reopened.encode());
        assert_eq!(
            w.canonical_bytes().unwrap(),
            replay.canonical_bytes().unwrap()
        );

        let mut counterfeit = bytes.clone();
        counterfeit[payload] ^= 1;
        assert!(matches!(
            Journal::reopen(&counterfeit),
            Err(JournalError::Checksum)
        ));
        assert!(matches!(
            Journal::describe(&counterfeit),
            Err(JournalError::Checksum)
        ));
        repair_crc(&mut counterfeit);
        assert!(matches!(
            Journal::reopen(&counterfeit),
            Err(JournalError::InvalidRecord)
        ));
        assert!(matches!(
            Journal::describe(&counterfeit),
            Err(JournalError::InvalidRecord)
        ));
        let mut reserved = bytes.clone();
        reserved[import_head + 31] = 1;
        repair_crc(&mut reserved);
        assert!(matches!(
            Journal::reopen(&reserved),
            Err(JournalError::InvalidRecord)
        ));
        assert!(matches!(
            Journal::describe(&reserved),
            Err(JournalError::InvalidRecord)
        ));
        let mut truncated = bytes.clone();
        truncated.remove(payload + 30);
        repair_crc(&mut truncated);
        assert!(Journal::reopen(&truncated).is_err());
        assert!(Journal::describe(&truncated).is_err());
        let mut wrong_version = bytes;
        wrong_version[3] = b'1';
        repair_crc(&mut wrong_version);
        assert!(Journal::reopen(&wrong_version).is_err());
        assert!(Journal::describe(&wrong_version).is_err());
        let mut empty_abj2 = old;
        empty_abj2[3] = b'2';
        repair_crc(&mut empty_abj2);
        assert!(Journal::reopen(&empty_abj2).is_err());
        assert!(Journal::describe(&empty_abj2).is_err());
    }

    #[test]
    fn import_cannot_overfill_existing_android_envelope() {
        let mut j = Journal::new(9181, Preset::Continents, 32).unwrap();
        let mut w = World::new(9181, Preset::Continents, 32).unwrap();
        let before = w.canonical_bytes().unwrap();
        // Synthetic capacity fixture: wire length, not 8,191 world operations.
        j.entries.resize(
            MAX_COMMANDS - 1,
            Entry {
                tick: 0,
                command: Command::Age(Age::Veilrain),
            },
        );
        assert!(matches!(
            j.commit(
                &mut w,
                Command::Import {
                    x: 0,
                    y: 0,
                    card: [0; CARD_BYTES]
                }
            ),
            Err(JournalError::Limit)
        ));
        assert_eq!(j.imports, 0);
        assert_eq!(j.entries.len(), MAX_COMMANDS - 1);
        assert_eq!(w.canonical_bytes().unwrap(), before);
        assert_eq!(MAX_BYTES, 262176);
    }

    #[test]
    fn failed_commands_do_not_add_records() {
        let mut j = Journal::new(9, Preset::Ring, 16).unwrap();
        let mut w = World::new(9, Preset::Ring, 16).unwrap();
        let before = j.encode();
        for c in [
            Command::Terrain {
                x: 200,
                y: 0,
                tool: Tool::Raise,
            },
            Command::Terrain {
                x: 0,
                y: 0,
                tool: Tool::Paint(EntropyMaterial::Air),
            },
            Command::Breed {
                x: 0,
                y: 0,
                parent_a: 1,
                parent_b: 2,
            },
        ] {
            assert!(j.commit(&mut w, c).is_err());
        }
        assert_eq!(j.encode(), before);
        w.advance().unwrap();
        assert!(matches!(
            j.advance(&mut w),
            Err(JournalError::WorldMismatch)
        ));
    }
    #[test]
    fn wardglint_abj3_wire_is_opt_in_and_old_prefix_stays_identical() {
        let mut plain = Journal::new(9181, Preset::BoxWorld, 16).unwrap();
        let mut w = World::new(9181, Preset::BoxWorld, 16).unwrap();
        plain.commit(&mut w, Command::Age(Age::Veilrain)).unwrap();
        let original = plain.encode();
        assert_eq!(&original[..4], b"ABJ1");
        assert_eq!(Journal::reopen(&original).unwrap().0.encode(), original);
        let r = crate::wardglint::Request {
            town: 1,
            defender: 1,
            hostile: 2,
        };
        assert!(plain.commit(&mut w, Command::Wardglint(r)).is_err());
        assert_eq!(plain.encode(), original);
        // Wire fixture only. Valid framing must not counterfeit civic authorization.
        plain.entries.push(Entry {
            tick: 0,
            command: Command::Wardglint(r),
        });
        let raw = plain.encode();
        assert_eq!(&raw[..4], b"ABJ3");
        assert_eq!(
            &raw[HEADER..HEADER + RECORD],
            &original[HEADER..HEADER + RECORD]
        );
        assert_eq!(raw[HEADER + RECORD + 8], 44);
        assert_eq!(Journal::decode(&raw).unwrap().encode(), raw);
        assert!(Journal::reopen(&raw).is_err());
        for (idx, v) in [
            (3, b'1'),
            (HEADER + RECORD + 10, 1),
            (HEADER + RECORD + 29, 1),
        ] {
            let mut corrupt = raw.clone();
            corrupt[idx] = v;
            repair_crc(&mut corrupt);
            assert!(Journal::decode(&corrupt).is_err());
        }
    }
    fn paid_plot() -> (Journal, World, u64) {
        let (mut j, mut w) = (
            Journal::new(4507, Preset::BoxWorld, 32).unwrap(),
            World::new(4507, Preset::BoxWorld, 32).unwrap(),
        );
        let (x, y) = (8..24)
            .flat_map(|y| (8..24).map(move |x| (x, y)))
            .find(|&(x, y)| {
                [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
                    .into_iter()
                    .all(|(x, y)| {
                        w.cell(x, y).is_some_and(|c| {
                            c.material == EntropyMaterial::Soil
                                && c.water_mu == 0
                                && c.soil_moisture_mu >= 260
                                && (120..=320).contains(&c.temp_d10)
                        })
                    })
            })
            .expect("known crop meadow");
        assert_eq!(
            j.commit(
                &mut w,
                Command::Found {
                    x,
                    y,
                    culture: Culture::Dawnfolk
                }
            )
            .unwrap(),
            Receipt::Found(1)
        );
        let Receipt::CropPlanted(id) = j
            .commit(
                &mut w,
                Command::PlantCrop {
                    town: 1,
                    x: x + 1,
                    y: y + 1,
                },
            )
            .unwrap()
        else {
            panic!("paid crop absent");
        };
        assert_eq!(w.civilizations().towns()[0].food, 16);
        (j, w, id)
    }

    #[test]
    fn farmhand_abj4_preserves_override_removal_and_cold_crop_progress() {
        let (mut j, mut w, id) = paid_plot();
        let old = j.encode();
        assert!(j.commit(&mut w, Command::ClearFarmhand(1)).is_err());
        assert!(j.commit(&mut w, Command::AssignFarmhand(u64::MAX)).is_err());
        assert_eq!(j.encode(), old);
        let Receipt::FarmhandAssigned { town, order } =
            j.commit(&mut w, Command::AssignFarmhand(id)).unwrap()
        else {
            panic!("no real worker assignment");
        };
        assert_eq!((town, order.plot), (1, id));
        assert_eq!(w.farmhand(town), Some(order));
        let assigned = j.encode();
        assert_eq!(&assigned[..4], b"ABJ4");
        assert_eq!(
            &assigned[HEADER..old.len() - 4],
            &old[HEADER..old.len() - 4]
        );
        let state = w.canonical_bytes().unwrap();
        assert!(j.commit(&mut w, Command::AssignFarmhand(id)).is_err());
        assert_eq!(w.canonical_bytes().unwrap(), state);
        assert_eq!(j.encode(), assigned);
        let (mut cj, mut cold) = Journal::reopen(&assigned).unwrap();
        assert_eq!(cold.farmhand(1), Some(order));
        for _ in 0..12 {
            j.advance(&mut w).unwrap();
            cj.advance(&mut cold).unwrap();
            assert_eq!(
                w.canonical_bytes().unwrap(),
                cold.canonical_bytes().unwrap()
            );
            if w.crop_receipts()
                .any(|r| r.id == id && r.event == crate::crop_plots::CropEvent::Harvested)
            {
                break;
            }
        }
        assert_eq!(
            w.crop_receipts()
                .filter(|r| r.id == id && r.event == crate::crop_plots::CropEvent::Harvested)
                .count(),
            1
        );
        assert_eq!(j.encode(), cj.encode());
        let (mut branch, mut released) = Journal::reopen(&assigned).unwrap();
        assert_eq!(
            branch
                .commit(&mut released, Command::ClearFarmhand(1))
                .unwrap(),
            Receipt::FarmhandCleared(1)
        );
        assert!(released.farmhand(1).is_none());
        let released_bytes = branch.encode();
        assert_eq!(&released_bytes[..4], b"ABJ4");
        assert_eq!(
            Journal::reopen(&released_bytes)
                .unwrap()
                .1
                .canonical_bytes()
                .unwrap(),
            released.canonical_bytes().unwrap()
        );
        for version in *b"1235" {
            let mut poison = released_bytes.clone();
            poison[3] = version;
            repair_crc(&mut poison);
            assert!(Journal::reopen(&poison).is_err());
        }
        let mut wrong = old;
        wrong[3] = b'4';
        repair_crc(&mut wrong);
        assert!(Journal::decode(&wrong).is_err());
        let mut wrong = assigned;
        let farm_record = wrong.len() - CHECKSUM - RECORD;
        wrong[farm_record + 29] = 1;
        repair_crc(&mut wrong);
        assert!(Journal::decode(&wrong).is_err());
        assert!(Journal::decode(&released_bytes[..released_bytes.len() - 1]).is_err());
    }

    #[test]
    fn farmhand_version_subsumes_older_feature_markers_without_changing_rows() {
        // Wire-only cross-feature coverage, not a claim of a live ward hit.
        let (mut j, _, id) = paid_plot();
        j.entries.push(Entry {
            tick: 0,
            command: Command::Wardglint(crate::wardglint::Request {
                town: 1,
                defender: 8,
                hostile: 4,
            }),
        });
        let v3 = j.encode();
        assert_eq!(&v3[..4], b"ABJ3");
        j.entries.push(Entry {
            tick: 0,
            command: Command::AssignFarmhand(id),
        });
        let v4 = j.encode();
        assert_eq!(&v4[..4], b"ABJ4");
        assert_eq!(&v4[HEADER..v3.len() - 4], &v3[HEADER..v3.len() - 4]);
        assert_eq!(Journal::decode(&v4).unwrap().encode(), v4);
        assert!(
            Journal::reopen(&v4).is_err(),
            "wire alone cannot authorize combat"
        );
        let mut donor = World::new(81, Preset::BoxWorld, 32).unwrap();
        let site = (8..24)
            .flat_map(|y| (8..24).map(move |x| (x, y)))
            .find(|&(x, y)| {
                donor
                    .cell(x, y)
                    .is_some_and(|c| Kind::AetherDrift.suitable(c) && c.water_mu <= 32)
            })
            .unwrap();
        let d = donor.spawn(Kind::AetherDrift, site.0, site.1).unwrap();
        let card = crate::trait_cards::TraitCard::from_blueprint(
            &donor.bestiary().get(d).unwrap().organism().blueprint,
        )
        .unwrap()
        .export_eth1();
        j.entries.push(Entry {
            tick: 0,
            command: Command::Import {
                x: site.0,
                y: site.1,
                card,
            },
        });
        j.imports = 1;
        let mixed = j.encode();
        assert_eq!(&mixed[..4], b"ABJ4");
        assert_eq!(Journal::decode(&mixed).unwrap().encode(), mixed);

        // Wire-only: combines real ETH1 encoding with prior feature rows.
        // Authorization is exercised separately by native replay.
        j.entries.push(Entry {
            tick: 0,
            command: Command::LaunchMigrant { source: 1, worker: 2, x: 9, y: 10 },
        });
        j.entries.push(Entry { tick: 0, command: Command::RecallMigrant(1) });
        let v5 = j.encode();
        assert_eq!(&v5[..4], b"ABJ5");
        assert_eq!(&v5[HEADER..mixed.len() - 4], &mixed[HEADER..mixed.len() - 4]);
        assert_eq!(Journal::decode(&v5).unwrap().encode(), v5);
        assert!(Journal::reopen(&v5).is_err(), "wire cannot authorize native orders");
        for version in *b"12346" {
            let mut wrong_version = v5.clone();
            wrong_version[3] = version;
            repair_crc(&mut wrong_version);
            assert!(Journal::decode(&wrong_version).is_err());
        }
        let mut spurious = mixed;
        spurious[3] = b'5';
        repair_crc(&mut spurious);
        assert!(Journal::decode(&spurious).is_err());

        let launch = v5.len() - CHECKSUM - 2 * RECORD;
        let recall = launch + RECORD;
        for (offset, value) in [
            (launch + 8, 255), // unknown tag
            (launch + 9, 32), // out-of-world x
            (launch + 16, 0), // zero source
            (launch + 20, 0), // zero worker
            (launch + 24, 1), // reserved bytes
            (recall + 9, 1), // recall has no coordinates
            (recall + 16, 0), // zero lease
        ] {
            let mut bad = v5.clone();
            bad[offset] = value;
            repair_crc(&mut bad);
            assert!(Journal::decode(&bad).is_err(), "offset {offset}");
        }
        assert!(Journal::decode(&v5[..v5.len() - 1]).is_err());
        let mut bad_crc = v5.clone();
        *bad_crc.last_mut().unwrap() ^= 1;
        assert!(Journal::decode(&bad_crc).is_err());

        // Wire-only: existing rows, including ETH1, retain their exact bytes.
        j.entries.push(Entry { tick: 0, command: Command::SetCivicExpansion(true) });
        let v6 = j.encode();
        assert_eq!(&v6[..4], b"ABJ6");
        assert_eq!(&v6[HEADER..v5.len() - CHECKSUM], &v5[HEADER..v5.len() - CHECKSUM]);
        assert_eq!(Journal::decode(&v6).unwrap().encode(), v6);
        assert!(Journal::reopen(&v6).is_err(), "wire cannot authorize native orders");

        j.entries.push(Entry { tick: 0, command: Command::Siltweave(crate::siltweave::SiltweaveSpec {
            x: 8, y: 8, radius: 1, intensity: Intensity::Grand,
        }) });
        let v7 = j.encode();
        assert_eq!(&v7[..4], b"ABJ7");
        assert_eq!(&v7[HEADER..v6.len() - CHECKSUM], &v6[HEADER..v6.len() - CHECKSUM]);
        assert_eq!(Journal::decode(&v7).unwrap().encode(), v7);
        assert!(Journal::reopen(&v7).is_err(), "wire cannot authorize native orders");
    }

    #[test]
    fn siltweave_abj7_structural_flags_and_native_no_transfer_do_not_upgrade_old_world() {
        let mut j = Journal::new(4507, Preset::BoxWorld, 32).unwrap();
        let mut w = World::new(4507, Preset::BoxWorld, 32).unwrap();
        let original = j.encode();
        let original_state = w.canonical_bytes().unwrap();
        let spec = crate::siltweave::SiltweaveSpec { x: 8, y: 8, radius: 1, intensity: Intensity::Grand };
        assert!(matches!(j.commit(&mut w, Command::Siltweave(spec)),
            Err(JournalError::Siltweave(crate::siltweave::SiltweaveError::NoTransfer))));
        assert_eq!(j.encode(), original);
        assert_eq!(w.canonical_bytes().unwrap(), original_state);

        // Wire-structured but not authorized by the native world above.
        j.entries.push(Entry { tick: 0, command: Command::Siltweave(spec) });
        let fixture = j.encode();
        assert_eq!(&fixture[..4], b"ABJ7");
        assert_eq!(Journal::decode(&fixture).unwrap().encode(), fixture);
        assert!(Journal::reopen(&fixture).is_err());
        for (offset, value) in [
            (HEADER + 8, 255), (HEADER + 9, 32), (HEADER + 11, 32),
            (HEADER + 13, 4), (HEADER + 14, 3), (HEADER + 15, 1), (HEADER + 16, 1),
            (3, b'1'), (3, b'2'), (3, b'3'), (3, b'4'), (3, b'5'), (3, b'6'), (3, b'8'),
        ] {
            let mut bad = fixture.clone();
            bad[offset] = value;
            repair_crc(&mut bad);
            assert!(Journal::decode(&bad).is_err(), "offset {offset}, value {value}");
        }
        assert!(Journal::decode(&fixture[..fixture.len() - 1]).is_err());
        let mut spurious = original;
        spurious[3] = b'7';
        repair_crc(&mut spurious);
        assert!(Journal::decode(&spurious).is_err());
    }

    #[test]
    fn civic_expansion_abj6_records_accepted_toggle_history_and_rejects_noncanonical_flags() {
        let (mut j, mut w, _) = paid_plot();
        let legacy = j.encode();
        let base_state = w.canonical_bytes().unwrap();
        assert!(!w.civic_expansion());
        assert!(j.commit(&mut w, Command::SetCivicExpansion(false)).is_err());
        assert_eq!(j.encode(), legacy);
        assert_eq!(w.canonical_bytes().unwrap(), base_state);

        assert_eq!(
            j.commit(&mut w, Command::SetCivicExpansion(true)).unwrap(),
            Receipt::CivicExpansionSet(true)
        );
        assert!(w.civic_expansion());
        let enabled = j.encode();
        assert_eq!(&enabled[..4], b"ABJ6");
        assert_eq!(&enabled[HEADER..legacy.len() - CHECKSUM], &legacy[HEADER..legacy.len() - CHECKSUM]);
        let (cold, cold_w) = Journal::reopen(&enabled).unwrap();
        assert!(cold_w.civic_expansion());
        assert_eq!(cold.encode(), enabled);
        let enabled_state = w.canonical_bytes().unwrap();
        assert_eq!(cold_w.canonical_bytes().unwrap(), enabled_state);
        assert!(j.commit(&mut w, Command::SetCivicExpansion(true)).is_err());
        assert_eq!(w.canonical_bytes().unwrap(), enabled_state);
        assert_eq!(j.encode(), enabled);

        assert_eq!(
            j.commit(&mut w, Command::SetCivicExpansion(false)).unwrap(),
            Receipt::CivicExpansionSet(false)
        );
        let disabled = j.encode();
        let (cold, cold_w) = Journal::reopen(&disabled).unwrap();
        assert!(!cold_w.civic_expansion());
        assert_eq!(cold.encode(), disabled);
        assert_eq!(&disabled[..4], b"ABJ6");
        assert_eq!(cold_w.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());

        let toggle = enabled.len() - CHECKSUM - RECORD;
        for (offset, value) in [
            (toggle + 13, 2), (toggle + 9, 1), (toggle + 14, 1), (toggle + 16, 1),
            (toggle + 8, 255), (3, b'1'), (3, b'2'), (3, b'3'), (3, b'4'),
            (3, b'5'), (3, b'7'),
        ] {
            let mut bad = enabled.clone();
            bad[offset] = value;
            repair_crc(&mut bad);
            assert!(Journal::reopen(&bad).is_err(), "offset {offset}, value {value}");
        }
        let mut no_history = legacy;
        no_history[3] = b'6';
        repair_crc(&mut no_history);
        assert!(Journal::reopen(&no_history).is_err());
        assert!(Journal::reopen(&enabled[..enabled.len() - 1]).is_err());
    }

    #[test]
    fn migrant_rejection_never_changes_legacy_history_or_state() {
        let (mut journal, mut world) = (
            Journal::new(4507, Preset::BoxWorld, 32).unwrap(),
            World::new(4507, Preset::BoxWorld, 32).unwrap(),
        );
        let original = journal.encode();
        let state = world.canonical_bytes().unwrap();
        for command in [
            Command::LaunchMigrant { source: 1, worker: 2, x: 9, y: 10 },
            Command::RecallMigrant(1),
        ] {
            assert!(journal.commit(&mut world, command).is_err());
            assert_eq!(journal.encode(), original);
            assert_eq!(world.canonical_bytes().unwrap(), state);
        }
    }
}

// Internal large-realm checkpoint and suffix qualification only.
#[cfg(any(test, feature = "private-durable-preview"))]
#[path = "local_segment.rs"]
mod local_segment;

#[cfg(feature = "private-durable-preview")]
pub use local_segment::{
    preview_authenticated_durable_slot, DurablePreviewError, DurableSlotDescriptor,
    DurableSlotPreview, PRIVATE_DURABLE_PROFILE, PRIVATE_DURABLE_RAIN_PROFILE,
};
