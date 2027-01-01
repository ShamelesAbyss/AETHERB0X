#![forbid(unsafe_code)]

pub mod actor_traces;
pub mod aethermire;
pub mod atlas_projection;
pub mod atmosphere;
pub mod bestiary;
pub mod biome_brush;
pub mod biome_creep;
pub mod calamities;
pub mod calamity_tape;
pub mod caravan_art;
pub mod carried_customs;
pub mod checkpoint_sections;
pub mod choir_stream;
pub mod chronicle;
pub mod civilizations;
pub mod common_defense;
mod crop_art;
pub mod crop_plots;
pub mod dominion;
pub mod era_checkpoint;
pub mod exotics;
pub mod field_specimens;
pub mod footbridge_art;
pub mod footbridges;
pub mod gales;
pub mod godcraft;
pub mod ground_checkpoint;
mod harbor_delivery_art;
pub mod harbor_pact;
pub mod hud;
pub mod industry;
pub mod journal;
pub mod kinship;
pub mod lineage;
pub mod pantheon;
pub mod living_ambience;
mod frontier_checkpoint;
pub mod local_checkpoint_payload;
mod migrant_route;
pub mod motion;
pub mod nexus_cursor;
pub mod observatory;
pub mod paint_stroke;
pub mod political;
pub mod realms;
pub mod population;
pub mod powers;
pub mod presentation;
pub mod realm_capsule;
pub mod reclamation;
pub mod relief_shading;
pub mod renown;
pub mod road_art;
pub mod road_traffic;
pub mod runic_patterns;
pub mod settlement_architecture;
pub mod settlers;
pub mod shorecraft;
pub mod skyfronts;
pub mod snapshots;
pub mod soundscape;
pub mod specimen_gallery;
pub mod specimen_studio;
pub mod staged_land_owners;
pub mod staged_life_owners;
pub mod staged_population_report;
pub mod staged_presentation_cursors;
pub mod staged_realm_history;
pub mod staged_realm_identity;
#[cfg(test)]
mod staged_farmhands;
#[cfg(test)]
mod migrant_test_support {
    use crate::{
        civilizations::{Culture, EventKind},
        journal::{Command, Journal, Receipt},
        Preset, Tool, World,
    };

    pub(crate) mod fixture {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/support/migrant_fixture.rs"
        ));
    }
}
#[cfg(test)]
mod staged_civic_policy;
pub mod staged_world_checkpoint;
pub mod staged_world_install;
pub mod studio;
pub mod studio_species_page;
pub mod studio_view;
pub mod terrain;
pub mod three_hearths;
pub mod siltweave;
pub mod tide_call;
pub mod tornado_art;
pub mod tornadoes;
pub mod trade_winds;
pub mod trait_book;
pub mod trait_cards;
mod valley_farms;
pub mod view;
pub mod voyage_wakes;
pub mod wardglint;
pub mod waves;
pub mod wildsong;
pub mod world_fx;
pub mod worldforge_bridge;

use eidolith::{
    aegis_governor::{
        AegisBudgetDecision, AegisGovernor, AegisProfile, HostHardwareLimits, HostTelemetryInput,
    },
    atlas::{AtlasError, AtlasStreamer, MemoryAtlasBackend},
    chronos::{ChronosConfig, ChronosError, ChronosWorld},
    entropy::{
        EdgePolicy, EntropyCell, EntropyError, EntropyGeometry, EntropyMaterial, EntropyWorld,
    },
    nexus::{NexusEngine, NexusError},
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
};
pub use terrain::Preset;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FarmhandOrder {
    pub plot: u64,
    pub worker: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FarmhandError {
    UnknownPlot,
    Ineligible,
    UnavailableWorker,
    Unchanged,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Ruleset {
    /// Official v0.1.0 simulation rules (ABJ1–ABJ7, header byte 15 = 0).
    #[default]
    V010 = 0,
    /// Milestone 3/4 Living Civilizations & God Tools rules (ABJ8, header byte 15 = 1).
    V020 = 1,
}

impl Ruleset {
    pub fn from_byte(b: u8) -> Option<Self> {
        match b {
            0 => Some(Self::V010),
            1 => Some(Self::V020),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub enum WorldError {
    CivicExpansionUnchanged,
    InvalidSide,
    InvalidTick,
    OutOfBounds,
    UnsupportedMaterial,
    VoyageRejected(civilizations::VoyageError),
    CaravanRejected(civilizations::CaravanError),
    CaravanNotCancellable,
    MigrationRejected(civilizations::MigrationError),
    WardglintRejected(wardglint::Reject),
    TraitRejected(bestiary::BestiaryError),
    CalamityRejected(calamities::CalamityError),
    CharterRejected,
    PopulationRejected(population::PopulationError),
    DecreeRejected(civilizations::DecreeError),
    ExoticRejected(exotics::ExtraError),
    RuneRejected(runic_patterns::RunicError),
    AuthorityMismatch,
    GaleRejected(gales::GaleError),
    BiomeRejected(biome_brush::BiomeReject),
    MireRejected(aethermire::MireError),
    TideRejected(tide_call::TideError),
    SkyfrontRejected(skyfronts::FrontError),
    TornadoRejected(tornadoes::StormError),
    RoadTrafficRejected(road_traffic::RoadError),
    FootbridgeRejected(footbridges::BridgeError),
    FieldRejected(field_specimens::FieldError),
    GroveAwakening(field_specimens::AwakenReject),
    SettlerRejected(settlers::SettlerError),
    CropRejected(crop_plots::CropError),
    FarmhandRejected(FarmhandError),
    FortRejected(civilizations::FortError),
    MagmaRejected,
    RulesetMismatch,
    StudioRejected(specimen_studio::StudioError),
    Atlas(AtlasError),
    Entropy(EntropyError),
    Chronos(ChronosError),
    Nexus(NexusError),
}

impl std::fmt::Display for WorldError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}

impl std::error::Error for WorldError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GaleReceipt {
    pub moved: u16,
    pub swept_contacts: u16,
    pub stopped: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StarfallScatterReceipt {
    pub terrain: powers::PowerReceipt,
    pub bowl_tiles: u16,
    pub animals: GaleReceipt,
}

impl From<AtlasError> for WorldError {
    fn from(value: AtlasError) -> Self {
        Self::Atlas(value)
    }
}
impl From<EntropyError> for WorldError {
    fn from(value: EntropyError) -> Self {
        Self::Entropy(value)
    }
}
impl From<ChronosError> for WorldError {
    fn from(value: ChronosError) -> Self {
        Self::Chronos(value)
    }
}
impl From<NexusError> for WorldError {
    fn from(value: NexusError) -> Self {
        Self::Nexus(value)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Raise,
    Lower,
    Rain,
    Quench,
    Ignite,
    Lava,
    Bloom,
    Blight,
    Paint(EntropyMaterial),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    /// Apply before advancing this tick, indexed from zero.
    pub tick: u64,
    pub x: u16,
    pub y: u16,
    pub tool: Tool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgeChange {
    pub tick: u64,
    pub previous: powers::Age,
    pub next: powers::Age,
}

const CIVIC_RENDEZVOUS_TICKS: u64 = 6;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CivicRendezvous {
    source: u32,
    worker: u32,
    last_tick: u64,
}

pub struct World {
    seed: u64,
    preset: Preset,
    side: u16,
    ruleset: Ruleset,
    nexus: NexusEngine,
    last_nexus_digest: Option<u64>,
    clock: ChronosWorld,
    surface: EntropyWorld,
    atlas: AtlasStreamer,
    paint_overrides: BTreeMap<(u16, u16), u16>,
    governor: AegisGovernor,
    bestiary: bestiary::Bestiary,
    age: powers::PowerState,
    age_changes: VecDeque<AgeChange>,
    age_cycle: Option<u64>,
    sounds: VecDeque<soundscape::SoundEvent>,
    next_sound_id: u64,
    civilizations: civilizations::Civilizations,
    annals: chronicle::Annals,
    previous_animals: BTreeMap<u64, (u16, u16)>,
    previous_exotics: BTreeMap<u32, (u16, u16)>,
    previous_boats: BTreeMap<u32, (u16, u16)>,
    previous_workers: BTreeMap<u32, (u16, u16)>,
    calamities: calamity_tape::CalamityTape,
    extinctions: VecDeque<(u64, bestiary::Kind)>,
    charters: BTreeMap<u64, u32>,
    industry: industry::Industry,
    craft_receipts: Vec<industry::CraftReceipt>,
    population: Option<population::Population>,
    population_report: population::PopulationReport,
    biome_creep: biome_creep::BiomeCreep,
    geology: std::cell::OnceCell<Option<worldforge_bridge::WorldforgeBridge>>,
    exotics: Option<exotics::ExtraFauna>,
    runes: runic_patterns::RunicPatterns,
    mire: aethermire::Aethermire,
    trails: Option<road_traffic::RoadTraffic>,
    bridges: Option<footbridges::Footbridges>,
    bridged_caravans: BTreeMap<u32, u32>,
    tornadoes: Option<tornadoes::Tornadoes>,
    tornado_receipts: VecDeque<tornadoes::StormReceipt>,
    skyfronts: Option<skyfronts::Skyfronts>,
    skyfront_receipts: VecDeque<(u64, skyfronts::FrontReceipt)>,
    field: Option<field_specimens::FieldSpecimens>,
    field_previous: BTreeMap<u64, (u16, u16)>,
    settlers: Option<settlers::Settlers>,
    crops: Option<crop_plots::CropPlots>,
    farmhands: BTreeMap<u32, FarmhandOrder>,
    farmhand_history: bool,
    civic_expansion: bool,
    civic_expansion_history: bool,
    realms: realms::Realms,
    civic_rendezvous: Option<CivicRendezvous>,
    crop_receipts: VecDeque<crop_plots::CropReceipt>,
    settler_receipts: VecDeque<(settlers::Receipt, Option<u32>)>,
    fx: world_fx::WorldFx,
    fx_serial: u64,
}

/// Timber debit for a one-cell public-world span.
pub const FOOTBRIDGE_WOOD: u16 = 2;

impl World {
    pub fn new(seed: u64, preset: Preset, side: u16) -> Result<Self, WorldError> {
        Self::new_with_ruleset(seed, preset, side, Ruleset::V010)
    }

    pub fn new_with_ruleset(
        seed: u64,
        preset: Preset,
        side: u16,
        ruleset: Ruleset,
    ) -> Result<Self, WorldError> {
        if !(16..=128).contains(&side) {
            return Err(WorldError::InvalidSide);
        }
        if preset.is_forged() {
            return Err(WorldError::RulesetMismatch);
        }
        Self::new_native_realm_with_ruleset(seed, preset, side, ruleset)
    }

    pub fn ruleset(&self) -> Ruleset {
        self.ruleset
    }

    pub fn encode_calamity_checkpoint(&self) -> Result<Vec<u8>, calamity_tape::TapeError> {
        self.calamities.encode()
    }

    /// New-world simulation. Legacy V020 is never silently upgraded.
    pub fn new_frontier(seed: u64, preset: Preset, side: u16) -> Result<Self, WorldError> {
        if preset.is_forged() {
            return Err(WorldError::RulesetMismatch);
        }
        Self::frontier_base(seed, preset, side)
    }

    // Worldforge requires Dominion. Only its constructor may return the new
    // recipes to callers, after installing the matching founding laws.
    fn frontier_base(seed: u64, preset: Preset, side: u16) -> Result<Self, WorldError> {
        if !matches!(side, 64 | 96 | 128 | 256) {
            return Err(WorldError::InvalidSide);
        }
        let mut w = Self::new_native_realm_with_ruleset(seed, preset, side, Ruleset::V020)?;
        w.civilizations = civilizations::Civilizations::new_with_frontier(
            seed, side, Ruleset::V020, true,
        );
        if preset == Preset::Watershed || preset.is_forged() {
            w.civilizations.households = Some(Default::default());
        }
        w.civic_expansion = true;
        w.industry = industry::Industry::frontier();
        Ok(w)
    }

    pub fn new_peaceful_frontier(seed: u64, preset: Preset, side: u16) -> Result<Self, WorldError> {
        let mut w = Self::new_frontier(seed,preset,side)?;
        w.civilizations.founding_peace();
        Ok(w)
    }

    pub fn is_frontier(&self) -> bool {
        self.civilizations.is_frontier()
    }

    // Legacy construction keeps the original public limits.
    #[cfg(test)]
    fn new_native_realm(seed: u64, preset: Preset, side: u16) -> Result<Self, WorldError> {
        Self::new_native_realm_with_ruleset(seed, preset, side, Ruleset::V010)
    }

    fn new_native_realm_with_ruleset(
        seed: u64,
        preset: Preset,
        side: u16,
        ruleset: Ruleset,
    ) -> Result<Self, WorldError> {
        if !checkpoint_sections::supports_stage_side(side) {
            return Err(WorldError::InvalidSide);
        }
        let dim = i32::from(side);
        let settings = nexus_cursor::profile(seed, side);
        let mut nexus = NexusEngine::initialize(settings)?;
        nexus.start()?;
        let mut surface = EntropyWorld::new(
            dim,
            dim,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            256,
        )?;
        let cells = terrain::build(seed, preset, side);
        if cells.len() != usize::from(side).pow(2) {
            return Err(WorldError::InvalidSide);
        }
        for (i, cell) in cells.into_iter().enumerate() {
            surface.set_cell((i as i32) % dim, (i as i32) / dim, cell)?;
        }
        let clock = ChronosWorld::new(ChronosConfig::standard(seed))?;
        let atlas = AtlasStreamer::new(
            seed,
            1,
            0,
            1024 * 1024,
            16,
            Arc::new(MemoryAtlasBackend::new()),
        );
        let governor = AegisGovernor::new(
            AegisProfile::Balanced,
            HostHardwareLimits::detect(settings.max_memory_bytes),
        );
        Ok(Self {
            seed,
            preset,
            side,
            ruleset,
            nexus,
            last_nexus_digest: None,
            clock,
            surface,
            atlas,
            paint_overrides: BTreeMap::new(),
            governor,
            bestiary: bestiary::Bestiary::for_world(seed, side, preset.is_forged()),
            age: powers::PowerState::default(),
            age_changes: VecDeque::with_capacity(32),
            age_cycle: None,
            sounds: VecDeque::new(),
            next_sound_id: 1,
            civilizations: {
                let mut civ = civilizations::Civilizations::new_with_ruleset(seed, side, ruleset);
                if (preset == Preset::Watershed || preset.is_forged()) && ruleset == Ruleset::V020 {
                    civ.households = Some(Default::default());
                }
                civ
            },
            annals: Default::default(),
            previous_animals: BTreeMap::new(),
            previous_exotics: BTreeMap::new(),
            previous_boats: BTreeMap::new(),
            previous_workers: BTreeMap::new(),
            calamities: calamity_tape::CalamityTape::new_with_ruleset(side, ruleset)
                .map_err(|_| WorldError::InvalidSide)?,
            extinctions: VecDeque::new(),
            charters: BTreeMap::new(),
            industry: industry::Industry::default(),
            craft_receipts: Vec::new(),
            population: None,
            population_report: population::PopulationReport::default(),
            biome_creep: biome_creep::BiomeCreep::new(seed),
            geology: std::cell::OnceCell::new(),
            exotics: None,
            runes: runic_patterns::RunicPatterns::default(),
            mire: aethermire::Aethermire::new(side).map_err(WorldError::MireRejected)?,
            trails: None,
            bridges: None,
            bridged_caravans: BTreeMap::new(),
            tornadoes: None,
            tornado_receipts: VecDeque::new(),
            skyfronts: None,
            skyfront_receipts: VecDeque::with_capacity(32),
            field: None,
            field_previous: BTreeMap::new(),
            settlers: None,
            crops: None,
            farmhands: BTreeMap::new(),
            farmhand_history: false,
            civic_expansion: false,
            civic_expansion_history: false,
            realms: Default::default(),
            civic_rendezvous: None,
            crop_receipts: VecDeque::with_capacity(48),
            settler_receipts: VecDeque::with_capacity(48),
            fx: world_fx::WorldFx::default(),
            fx_serial: 1,
        })
    }

    pub fn age(&self) -> powers::Age {
        self.age.age()
    }

    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// WorldForge VI/VII projected cores are display evidence, not an
    /// alternate authoritative replacement for the top-down live surface.
    pub fn geology(&self) -> Option<&worldforge_bridge::WorldforgeBridge> {
        self.geology
            .get_or_init(|| worldforge_bridge::WorldforgeBridge::build(self.seed))
            .as_ref()
    }

    pub fn breed(
        &mut self,
        parent_a: u64,
        parent_b: u64,
        x: u16,
        y: u16,
    ) -> Result<u64, bestiary::BestiaryError> {
        if self.exotic_occupies(x, y) || self.field_occupies(x, y) {
            return Err(bestiary::BestiaryError::Occupied);
        }
        let cell = self.cell(x, y).ok_or(bestiary::BestiaryError::Bounds)?;
        let id = self.bestiary.breed(parent_a, parent_b, x, y, cell)?;
        if let Some(creature) = self.bestiary.get(id) {
            self.note_sound(
                x,
                soundscape::EventKind::Creature {
                    species: creature.kind as u32,
                    individual: id,
                },
            );
        }
        Ok(id)
    }

    pub fn set_age(&mut self, tick: u64, age: powers::Age) -> Result<bool, WorldError> {
        let mut changed = self.age;
        let applied = changed.set_age(self, tick, age)?;
        if applied {
            if self.age_changes.len() == 32 {
                self.age_changes.pop_front();
            }
            if let Some(next) = self.age_cycle.as_mut() {
                *next = tick.saturating_add(96);
            }
            self.age_changes.push_back(AgeChange {
                tick,
                previous: self.age.age(),
                next: age,
            });
        }
        self.age = changed;
        Ok(applied)
    }

    pub fn field(&self) -> Option<&field_specimens::FieldSpecimens> {
        self.field.as_ref()
    }

    pub fn field_previous_tile(&self, id: u64) -> Option<(u16, u16)> {
        self.field_previous.get(&id).copied()
    }

    fn field_occupies(&self, x: u16, y: u16) -> bool {
        self.field.as_ref().is_some_and(|field| {
            field
                .individuals()
                .any(|specimen| specimen.tile() == (x, y))
        })
    }

    pub fn deploy_specimen(
        &mut self,
        entry: specimen_studio::CatalogEntry,
        stage: eidolith_ethelia::blueprint::DevelopmentalStage,
        design: u32,
        x: u16,
        y: u16,
    ) -> Result<u64, WorldError> {
        if self.population.is_some() {
            return Err(WorldError::AuthorityMismatch);
        }
        let tick = self.tick();
        let card = specimen_studio::author(self.seed, design, entry, stage)
            .map_err(WorldError::StudioRejected)?
            .card;
        let surface = &self.surface;
        let regular = &self.bestiary;
        let exotics = self.exotics.as_ref();
        let occupied = |x, y| {
            regular.individuals().any(|a| (a.x, a.y) == (x, y))
                || exotics.is_some_and(|r| r.individuals().any(|a| (a.x, a.y) == (x, y)))
        };
        let terrain = |x, y| surface.get_cell(i32::from(x), i32::from(y));
        if let Some(field) = self.field.as_mut() {
            field
                .deploy(entry, &card.export_eth1(), x, y, terrain, occupied)
                .map_err(WorldError::FieldRejected)
        } else {
            let mut active = field_specimens::FieldSpecimens::new(self.side, tick)
                .map_err(WorldError::FieldRejected)?;
            let id = active
                .deploy(entry, &card.export_eth1(), x, y, terrain, occupied)
                .map_err(WorldError::FieldRejected)?;
            self.field = Some(active);
            Ok(id)
        }
    }

    /// Native owner for the explicit ABJ9 command; legacy replay never calls it.
    pub(crate) fn awaken_field_grove(&mut self, id: u64, x: u16, y: u16) -> Result<(), WorldError> {
        if self.ruleset != Ruleset::V020 || self.population.is_some() {
            return Err(WorldError::RulesetMismatch);
        }
        self.nexus.check_thread_affinity()?;
        let field = self.field.as_mut().ok_or(WorldError::GroveAwakening(
            field_specimens::AwakenReject::Missing,
        ))?;
        let plan = field
            .stage_awakening(&self.surface, id, (x, y))
            .map_err(WorldError::GroveAwakening)?;
        field
            .commit_awakening(&mut self.surface, plan)
            .map_err(WorldError::GroveAwakening)
    }

    pub fn crops(&self) -> Option<&crop_plots::CropPlots> {
        self.crops.as_ref()
    }

    pub fn crop_receipts(&self) -> impl DoubleEndedIterator<Item = &crop_plots::CropReceipt> {
        self.crop_receipts.iter()
    }

    pub fn build_fort(&mut self, town: u32) -> Result<(), WorldError> {
        let surface = &self.surface;
        self.civilizations
            .build_fort(town, |x, y| surface.get_cell(i32::from(x), i32::from(y)))
            .map_err(WorldError::FortRejected)
    }

    pub fn plant_crop(&mut self, town: u32, x: u16, y: u16) -> Result<u64, WorldError> {
        let tick = self.tick();
        let light = ((u32::from(self.age().weather().daylight_permille) * 255) / 1000) as u8;
        let lease = crop_lease(&self.civilizations, town, (x, y));
        let terrain = |p| crop_site(&self.surface, light, p);
        let debit = || {
            self.civilizations.try_debit_industry(
                town,
                industry::Stores {
                    food: 2,
                    wood: 0,
                    stone: 0,
                },
            )
        };
        if let Some(plots) = self.crops.as_mut() {
            plots
                .plant(town, (x, y), |_, _| lease, terrain, debit)
                .map_err(WorldError::CropRejected)
        } else {
            let mut plots =
                crop_plots::CropPlots::new(self.side, tick).map_err(WorldError::CropRejected)?;
            let id = plots
                .plant(town, (x, y), |_, _| lease, terrain, debit)
                .map_err(WorldError::CropRejected)?;
            self.crops = Some(plots);
            Ok(id)
        }
    }

    /// Explicit opt-in; ordinary planting never assigns a worker. This native
    /// owner is not yet exposed through the public portable journal.
    pub fn assign_farmhand(&mut self, plot: u64) -> Result<(u32, FarmhandOrder), WorldError> {
        let error = WorldError::FarmhandRejected;
        let plot = self
            .crops
            .as_ref()
            .and_then(|r| r.plots().iter().find(|p| p.id() == plot))
            .ok_or_else(|| error(FarmhandError::UnknownPlot))?;
        let (town, tile) = (plot.town(), plot.tile());
        let home = self
            .civilizations
            .towns()
            .iter()
            .find(|t| t.id == town)
            .ok_or_else(|| error(FarmhandError::Ineligible))?;
        if !crop_lease(&self.civilizations, town, tile)
            || tile.0.abs_diff(home.x) > 6
            || tile.1.abs_diff(home.y) > 6
        {
            return Err(error(FarmhandError::Ineligible));
        }
        if self
            .farmhand(town)
            .is_some_and(|order| order.plot == plot.id())
        {
            return Err(error(FarmhandError::Unchanged));
        }
        let worker = self
            .civilizations
            .workers()
            .iter()
            .filter(|w| {
                w.town == town
                    && w.hp > 0
                    && w.x.abs_diff(home.x) <= 6
                    && w.y.abs_diff(home.y) <= 6
                    && !self.civilizations.worker_away(w.id)
            })
            .min_by_key(|w| {
                (
                    u32::from(w.x.abs_diff(tile.0)) + u32::from(w.y.abs_diff(tile.1)),
                    w.id,
                )
            })
            .ok_or_else(|| error(FarmhandError::UnavailableWorker))?;
        let order = FarmhandOrder {
            plot: plot.id(),
            worker: worker.id,
        };
        // There is at most one slot per real stock-bounded native town.
        self.farmhands.insert(town, order);
        self.farmhand_history = true;
        if self
            .civic_rendezvous
            .is_some_and(|ticket| ticket.worker == order.worker)
        {
            self.civic_rendezvous = None;
        }
        Ok((town, order))
    }

    pub fn farmhand(&self, town: u32) -> Option<FarmhandOrder> {
        self.farmhands.get(&town).copied()
    }

    pub fn clear_farmhand(&mut self, town: u32) -> bool {
        self.farmhands.remove(&town).is_some()
    }

    fn prune_farmhands(&mut self) {
        let civ = &self.civilizations;
        let crops = self.crops.as_ref();
        self.farmhands.retain(|&town, order| {
            let Some(plot) = crops.and_then(|r| r.plots().iter().find(|p| p.id() == order.plot))
            else {
                return false;
            };
            plot.town() == town
                && crop_lease(civ, town, plot.tile())
                && civ
                    .workers()
                    .iter()
                    .any(|w| w.id == order.worker && w.town == town && w.hp > 0)
        });
    }

    pub fn harvest_crop(&mut self, id: u64) -> Result<crop_plots::CropReceipt, WorldError> {
        let light = ((u32::from(self.age().weather().daylight_permille) * 255) / 1000) as u8;
        let plot = self
            .crops
            .as_ref()
            .and_then(|r| r.plots().iter().find(|p| p.id() == id))
            .copied()
            .ok_or(WorldError::CropRejected(crop_plots::CropError::Unknown))?;
        let lease = crop_lease(&self.civilizations, plot.town(), plot.tile());
        let plots = self
            .crops
            .as_mut()
            .ok_or(WorldError::CropRejected(crop_plots::CropError::Unknown))?;
        let r = plots
            .harvest(
                id,
                |_, _| lease,
                |p| crop_site(&self.surface, light, p),
                |town, food| self.civilizations.try_credit_crop(town, food),
            )
            .map_err(WorldError::CropRejected)?;
        self.note_crop(r);
        self.prune_farmhands();
        self.note_sound(r.tile.0, soundscape::EventKind::Bloom);
        Ok(r)
    }

    fn note_crop(&mut self, r: crop_plots::CropReceipt) {
        if self.crop_receipts.len() >= 48 {
            self.crop_receipts.pop_front();
        }
        self.crop_receipts.push_back(r);
    }

    fn step_crops(&mut self, tick: u64) -> Result<(), WorldError> {
        let light = ((u32::from(self.age().weather().daylight_permille) * 255) / 1000) as u8;
        let Some(plots) = self.crops.as_mut() else {
            return Ok(());
        };
        let events = plots
            .step(
                tick,
                |town, p| crop_lease(&self.civilizations, town, p),
                |p| crop_site(&self.surface, light, p),
            )
            .map_err(WorldError::CropRejected)?;
        let ready: Vec<_> = plots
            .plots()
            .iter()
            .filter(|p| {
                p.is_mature()
                    && self.civilizations.workers().iter().any(|w| {
                        w.town == p.town()
                            && !self.civilizations.worker_migrating(w.id)
                            && (w.x, w.y) == p.tile()
                            && w.job == civilizations::Job::Forage
                    })
            })
            .map(crop_plots::CropPlot::id)
            .collect();
        for r in events {
            self.note_crop(r);
        }
        for id in ready {
            match self.harvest_crop(id) {
                Ok(_) | Err(WorldError::CropRejected(crop_plots::CropError::CreditRejected)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }

    /// OFF unless explicitly enabled by the realm owner. Disabling never
    /// cancels or teleports an existing paid traveler.
    pub fn civic_expansion(&self) -> bool {
        self.civic_expansion
    }

    // The journal must own the eventual call; no application enables this
    // while constructing or opening a normal realm.
    pub(crate) fn set_civic_expansion(&mut self, enabled: bool) -> Result<(), WorldError> {
        if enabled == self.civic_expansion {
            return Err(WorldError::CivicExpansionUnchanged);
        }
        self.civic_expansion = enabled;
        self.civic_expansion_history = true;
        if !enabled {
            self.civic_rendezvous = None;
        }
        Ok(())
    }

    fn civic_candidates(&self, at_home: bool) -> Vec<(civilizations::Town, u32)> {
        use civilizations::{Relation, MIGRATION_FOOD, MIGRATION_WOOD};
        let civ = &self.civilizations;
        let mut candidates = civ.towns()
            .iter()
            .filter_map(|town| {
                let reserve = if civ.dominion_law().is_some() {
                    let people = civ.population(town.id);
                    if people < 8 || civ.house_count(town.id) < 2 {
                        return None;
                    }
                    (3 * people).min(usize::from(u16::MAX)) as u16
                } else {
                    2 * u16::from(town.residents)
                };
                if town.residents < 4
                    || town.hungry_ticks != 0
                    || town.food < reserve.saturating_add(MIGRATION_FOOD)
                    || town.wood < MIGRATION_WOOD
                    || civ.towns().iter().any(|other| {
                        other.residents > 0
                            && town.id != other.id
                            && civ.relation(town.id, other.id) == Some(Relation::War)
                    })
                {
                    return None;
                }
                let leader = civ.leader(town.id)?;
                let assigned = self.farmhand(town.id);
                let worker = civ
                    .workers()
                    .iter()
                    .filter(|w| {
                        let distance =
                            u32::from(w.x.abs_diff(town.x)) + u32::from(w.y.abs_diff(town.y));
                        let location_ok = if at_home {
                            distance == 0
                        } else {
                            (1..=CIVIC_RENDEZVOUS_TICKS as u32).contains(&distance)
                        };
                        w.town == town.id
                            && location_ok
                            && w.hp >= 70
                            && w.id != leader.worker_id
                            && !civ.worker_away(w.id)
                            && !civ.is_hauling(w.id)
                            && !assigned.is_some_and(|assignment| assignment.worker == w.id)
                    })
                    .map(|w| w.id)
                    .min()?;
                Some((*town, worker))
            })
            .collect::<Vec<_>>();
        candidates.sort_unstable_by_key(|(town, _)| (std::cmp::Reverse(town.food), town.id));
        if self.is_frontier() && !candidates.is_empty() {
            // Rotate the first survey, so blocked inland halls cannot
            // monopolise the route budget of distant frontier villages.
            let interval = if civ.dominion_law().is_some() { dominion::COUNCIL_TICKS } else { 16 };
            let first = (self.tick() / interval) as usize % candidates.len();
            candidates.rotate_left(first);
            candidates.truncate(4);
        } else {
            candidates.truncate(1);
        }
        candidates
    }

    fn consider_civic_expansion(&mut self, tick: u64) -> Option<u32> {
        const COUNCIL_INTERVAL: u64 = 32;
        if !self.civic_expansion || (!self.is_frontier() && self.migration_status().is_some()) {
            self.civic_rendezvous = None;
            return None;
        }
        if let Some(ticket) = self.civic_rendezvous {
            let possible = !self
                .farmhand(ticket.source)
                .is_some_and(|f| f.worker == ticket.worker)
                && self
                    .civilizations
                    .council_home_step(ticket.source, ticket.worker, |x, y| self.cell(x, y))
                    .is_some();
            if !possible || tick > ticket.last_tick {
                self.civic_rendezvous = None;
                return None;
            }
            let sponsor = self
                .civilizations
                .towns()
                .iter()
                .find(|t| t.id == ticket.source)
                .copied()?;
            if self
                .civilizations
                .workers()
                .iter()
                .any(|w| w.id == ticket.worker && (w.x, w.y) == (sponsor.x, sponsor.y))
            {
                self.civic_rendezvous = None;
                return self.survey_civic_expansion(sponsor, ticket.worker);
            }
            if tick == ticket.last_tick {
                self.civic_rendezvous = None;
            }
            return None;
        }
        let interval = if self.civilizations.dominion_law().is_some() {
            dominion::COUNCIL_TICKS
        } else if self.is_frontier() { 16 } else { COUNCIL_INTERVAL };
        if tick == 0 || tick % interval != 0 {
            return None;
        }
        let mut first = None;
        let mut launched_count=0;
        let surveys=1+self.civilizations.towns().len()/8;
        for (sponsor, worker) in self.civic_candidates(true) {
            let launched = self.survey_civic_expansion(sponsor, worker);
            if !self.is_frontier(){return launched;}
            if let Some(id)=launched{
                first.get_or_insert(id);
                launched_count+=1;
                if launched_count>=surveys{break;}
            }
        }
        if first.is_some(){return first;}
        let (sponsor, worker) = self.civic_candidates(false).into_iter().next()?;
        // No reservation, escrow, transfer, or launch receipt exists yet.
        self.civilizations
            .council_home_step(sponsor.id, worker, |x, y| self.cell(x, y))?;
        let last_tick = tick.checked_add(CIVIC_RENDEZVOUS_TICKS)?;
        self.civic_rendezvous = Some(CivicRendezvous {
            source: sponsor.id,
            worker,
            last_tick,
        });
        None
    }

    fn survey_civic_expansion(&mut self, sponsor: civilizations::Town, worker: u32) -> Option<u32> {
        let (radius, previews) = if self.is_frontier(){(14i16,16)}else{(9,6)};
        let plan = dominion::Plan::new(self);
        let spacing = if plan.is_some() { dominion::CHARTER_SPACING } else { 6 };
        // Keep surveys within the verified sixteen-edge marching limit.
        let mut sites = Vec::with_capacity(64);
        for dy in -radius..=radius {
            for dx in -radius..=radius {
                let span = dx.unsigned_abs() + dy.unsigned_abs();
                if !(spacing..=radius as u16).contains(&span) {
                    continue;
                }
                let (Some(x), Some(y)) = (
                    sponsor.x.checked_add_signed(dx),
                    sponsor.y.checked_add_signed(dy),
                ) else {
                    continue;
                };
                if self.civilizations.owner_at(x, y).is_some()
                    || self.civilizations.towns().iter().any(|town| {
                        u32::from(town.x.abs_diff(x)) + u32::from(town.y.abs_diff(y)) < u32::from(spacing)
                    })
                {
                    continue;
                }
                let Some(cell) = self.cell(x, y) else {
                    continue;
                };
                if !cell.material.is_solid()
                    || cell.burning
                    || cell.is_pillar
                    || cell.water_mu > 32
                    || cell.ice_mu != 0
                    || cell.lava_mu != 0
                    || cell.temp_d10 > sponsor.culture.traits().heat_limit
                    || plan.as_ref().is_some_and(|p| !p.supports_colony(self, x, y))
                {
                    continue;
                }
                let non_axial = dx != 0 && dy != 0;
                let poor = self.is_frontier() && cell.soil_moisture_mu<12 && cell.vegetation_mu<5;
                let inland=self.is_frontier() && !self.has_harbor(x,y);
                sites.push((
                    poor,
                    inland,
                    span,
                    non_axial,
                    std::cmp::Reverse(cell.soil_moisture_mu),
                    x,
                    y,
                ));
            }
        }
        sites.sort_unstable();
        for (_, _, _, _, _, x, y) in sites.into_iter().take(previews) {
            if self.preview_migration(sponsor.id, worker, x, y, plan.as_ref()).is_ok() {
                // Same owner and unchanged terrain, no side effects until
                // the existing exact paid admission succeeds.
                return self.launch_migration(sponsor.id, worker, x, y).ok();
            }
        }
        None
    }

    fn migration_site_precheck(
        &self,
        worker: u32,
        x: u16,
        y: u16,
        plan: Option<&dominion::Plan>,
    ) -> Result<(), WorldError> {
        use civilizations::MigrationError;
        let error = WorldError::MigrationRejected;
        // Reuse one survey for all candidate previews from a council.
        // The paid launch always makes its own final live check.
        let vacant = plan.map_or_else(
            || dominion::Plan::vacant(self, x, y),
            |p| p.allows(0, (x, y)),
        );
        if x >= self.side || y >= self.side || !vacant {
            return Err(error(MigrationError::Site));
        }
        if self.farmhands.values().any(|order| order.worker == worker) {
            return Err(error(MigrationError::Farmhand));
        }
        // Existing actors are authoritative; checking only the candidate
        // site avoids treating rendered sprites as ownership or obstacles.
        if self.exotic_occupies(x, y)
            || self.field_occupies(x, y)
            || self.bestiary.individuals().any(|a| (a.x, a.y) == (x, y))
            || self.population.as_ref().is_some_and(|population| {
                population
                    .region_actors((x / 16) as u8, (y / 16) as u8)
                    .is_some_and(|mut actors| actors.any(|a| a.health > 0 && (a.x, a.y) == (x, y)))
            })
            || self
                .settlers
                .as_ref()
                .is_some_and(|owner| owner.parties().iter().any(|party| party.tile() == (x, y)))
        {
            return Err(error(MigrationError::Occupied));
        }
        Ok(())
    }

    pub(crate) fn can_launch_migration(
        &self,
        town: u32,
        worker: u32,
        x: u16,
        y: u16,
    ) -> Result<(), WorldError> {
        self.preview_migration(town, worker, x, y, None)
    }

    fn preview_migration(
        &self,
        town: u32,
        worker: u32,
        x: u16,
        y: u16,
        plan: Option<&dominion::Plan>,
    ) -> Result<(), WorldError> {
        self.migration_site_precheck(worker, x, y, plan)?;
        self.civilizations
            .can_launch_migration(town, worker, (x, y), |xx, yy| self.cell(xx, yy))
            .map_err(WorldError::MigrationRejected)
    }

    pub fn migration_status(&self) -> Option<civilizations::MigrationStatus> {
        self.civilizations.migration_status()
    }

    /// Exact paid charter: explicit journal action or enabled native council.
    pub(crate) fn launch_migration(
        &mut self,
        town: u32,
        worker: u32,
        x: u16,
        y: u16,
    ) -> Result<u32, WorldError> {
        self.migration_site_precheck(worker, x, y, None)?;
        let surface = &self.surface;
        let lease = self
            .civilizations
            .launch_migration(town, worker, (x, y), |tx, ty| {
                surface.get_cell(i32::from(tx), i32::from(ty))
            })
            .map_err(WorldError::MigrationRejected)?;
        self.civic_rendezvous = None;
        Ok(lease)
    }

    /// Record recall intent. The existing worker traverses the legal return
    /// route during later native ticks; absolutely no immediate refund.
    pub(crate) fn recall_migration(&mut self, id: u32) -> Result<(), WorldError> {
        self.civilizations
            .recall_migration(id)
            .map_err(WorldError::MigrationRejected)
    }

    pub fn settlers(&self) -> Option<&settlers::Settlers> {
        self.settlers.as_ref()
    }

    pub fn settler_receipts(
        &self,
    ) -> impl DoubleEndedIterator<Item = &(settlers::Receipt, Option<u32>)> {
        self.settler_receipts.iter()
    }

    pub fn founding_cultures(&self) -> &'static [civilizations::Culture] {
        if self.civilizations.dominion_law().is_some() {
            &civilizations::Culture::DOMINION
        } else {
            &civilizations::Culture::ALL
        }
    }

    pub fn send_settlers(
        &mut self,
        culture: civilizations::Culture,
        x: u16,
        y: u16,
    ) -> Result<u64, WorldError> {
        if !self.founding_cultures().contains(&culture) {
            return Err(WorldError::SettlerRejected(
                settlers::SettlerError::Ineligible,
            ));
        }
        let tick = self.tick();
        let terrain = |p| settler_ground(&self.surface, self.side, p);
        let eligible = |c, p| settler_site(&self.surface, &self.civilizations, c, p);
        if let Some(state) = self.settlers.as_mut() {
            state
                .charter(culture, (x, y), eligible, terrain)
                .map_err(WorldError::SettlerRejected)
        } else {
            let mut state =
                settlers::Settlers::new(self.side, tick).map_err(WorldError::SettlerRejected)?;
            let id = state
                .charter(culture, (x, y), eligible, terrain)
                .map_err(WorldError::SettlerRejected)?;
            self.settlers = Some(state);
            Ok(id)
        }
    }

    pub fn cancel_settlers(&mut self, id: u64) -> Result<(), WorldError> {
        let r = self
            .settlers
            .as_mut()
            .ok_or(WorldError::SettlerRejected(settlers::SettlerError::Unknown))?
            .cancel(id)
            .map_err(WorldError::SettlerRejected)?;
        self.note_settler_receipt(r, None);
        Ok(())
    }

    fn note_settler_receipt(&mut self, r: settlers::Receipt, town: Option<u32>) {
        if self.settler_receipts.len() >= 48 {
            self.settler_receipts.pop_front();
        }
        self.settler_receipts.push_back((r, town));
    }

    fn step_settlers(&mut self, tick: u64) -> Result<(), WorldError> {
        let Some(state) = self.settlers.as_mut() else {
            return Ok(());
        };
        let results = state
            .step(
                tick,
                |p| settler_ground(&self.surface, self.side, p),
                |c, p| settler_site(&self.surface, &self.civilizations, c, p),
            )
            .map_err(WorldError::SettlerRejected)?;
        for r in results {
            self.note_settler_receipt(r, None);
            if r.kind == settlers::ReceiptKind::Proposed {
                let town = self.found(r.culture, r.tile.0, r.tile.1);
                let receipt = self
                    .settlers
                    .as_mut()
                    .ok_or(WorldError::SettlerRejected(settlers::SettlerError::Unknown))?
                    .resolve(r.id, town.is_some())
                    .map_err(WorldError::SettlerRejected)?;
                self.note_settler_receipt(receipt, town);
            }
        }
        Ok(())
    }

    pub fn skyfronts(&self) -> Option<&skyfronts::Skyfronts> {
        self.skyfronts.as_ref()
    }
    pub fn skyfront_receipts(
        &self,
    ) -> impl DoubleEndedIterator<Item = &(u64, skyfronts::FrontReceipt)> {
        self.skyfront_receipts.iter()
    }
    pub fn cast_skyfront(&mut self, spec: skyfronts::FrontSpec) -> Result<u32, WorldError> {
        if let Some(fronts) = self.skyfronts.as_mut() {
            return fronts.cast(spec).map_err(WorldError::SkyfrontRejected);
        }
        let mut fronts = skyfronts::Skyfronts::new_at(self.side, self.tick())
            .map_err(WorldError::SkyfrontRejected)?;
        let id = fronts.cast(spec).map_err(WorldError::SkyfrontRejected)?;
        self.skyfronts = Some(fronts);
        Ok(id)
    }
    fn step_skyfronts(&mut self, tick: u64) -> Result<(), WorldError> {
        let Some(fronts) = self.skyfronts.as_ref() else {
            return Ok(());
        };
        let plan = fronts
            .plan_step(tick, |x, y| self.cell(x, y))
            .map_err(WorldError::SkyfrontRejected)?;
        for ((x, y), cell) in plan.edits {
            self.surface.set_cell(i32::from(x), i32::from(y), cell)?;
        }
        self.skyfronts = Some(plan.next);
        for r in plan.receipts {
            if self.skyfront_receipts.len() >= 32 {
                self.skyfront_receipts.pop_front();
            }
            self.skyfront_receipts.push_back((tick, r));
        }
        Ok(())
    }

    pub fn cast_tide(
        &mut self,
        spec: tide_call::TideSpec,
    ) -> Result<tide_call::TideReceipt, WorldError> {
        let plan = tide_call::plan(spec, self.side, |x, y| self.cell(x, y))
            .map_err(WorldError::TideRejected)?;
        for ((x, y), cell) in plan.edits {
            self.surface.set_cell(i32::from(x), i32::from(y), cell)?;
        }
        if plan.receipt.moved_mu > 0 {
            self.note_sound(spec.x, soundscape::EventKind::Water);
            self.record_fx(
                [spec.x, spec.y],
                world_fx::FxKind::Splash,
                plan.receipt.changed_tiles,
                None,
            );
        }
        Ok(plan.receipt)
    }

    pub fn mire(&self) -> &aethermire::Aethermire {
        &self.mire
    }

    pub fn cast_mire(&mut self, x: u16, y: u16) -> Result<u16, WorldError> {
        let cell = self.cell(x, y).ok_or(WorldError::OutOfBounds)?;
        let amount = self
            .mire
            .deposit(x, y, 72, cell)
            .map_err(WorldError::MireRejected)?;
        self.record_fx([x, y], world_fx::FxKind::Rune, amount, None);
        Ok(amount)
    }

    pub fn age_changes(&self) -> impl DoubleEndedIterator<Item = &AgeChange> {
        self.age_changes.iter()
    }

    pub fn age_cycle(&self) -> Option<u64> {
        self.age_cycle
    }
    pub fn set_age_cycle(&mut self, enabled: bool) -> Result<bool, WorldError> {
        let active = self.age_cycle.is_some();
        if active == enabled {
            return Ok(false);
        }
        self.age_cycle = if enabled {
            Some(self.tick().checked_add(96).ok_or(WorldError::InvalidTick)?)
        } else {
            None
        };
        Ok(true)
    }

    pub fn bestiary(&self) -> &bestiary::Bestiary {
        &self.bestiary
    }

    pub fn population(&self) -> Option<&population::Population> {
        self.population.as_ref()
    }

    pub fn exotics(&self) -> Option<&exotics::ExtraFauna> {
        self.exotics.as_ref()
    }

    pub fn spawn_exotic(
        &mut self,
        recipe: exotics::Recipe,
        x: u16,
        y: u16,
    ) -> Result<u32, WorldError> {
        if self.population.is_some() {
            return Err(WorldError::AuthorityMismatch);
        }
        if self.field_occupies(x, y) || self.bestiary.individuals().any(|a| a.x == x && a.y == y) {
            return Err(WorldError::ExoticRejected(exotics::ExtraError::Occupied));
        }
        let cell = self.cell(x, y).ok_or(WorldError::OutOfBounds)?;
        let id = if let Some(registry) = self.exotics.as_mut() {
            registry.spawn(recipe, x, y, cell)
        } else {
            let mut empty = exotics::ExtraFauna::new(self.seed, self.side);
            let id = empty
                .spawn(recipe, x, y, cell)
                .map_err(WorldError::ExoticRejected)?;
            self.exotics = Some(empty);
            Ok(id)
        }
        .map_err(WorldError::ExoticRejected)?;
        self.record_fx([x, y], world_fx::FxKind::Rune, 1, Some(u64::from(id)));
        self.note_sound(
            x,
            soundscape::EventKind::Creature {
                species: 32 + recipe as u32,
                individual: u64::from(id),
            },
        );
        Ok(id)
    }

    pub fn runes(&self) -> &runic_patterns::RunicPatterns {
        &self.runes
    }

    pub fn seed_runes(
        &mut self,
        origin: [u16; 2],
        size: [u8; 2],
        rule: runic_patterns::Rule,
        stamp: runic_patterns::Stamp,
    ) -> Result<u16, WorldError> {
        let accepted = self
            .runes
            .seed(&self.surface, origin, size, rule, stamp)
            .map_err(WorldError::RuneRejected)?;
        if accepted > 0 {
            self.record_fx(origin, world_fx::FxKind::Rune, accepted, None);
            self.note_sound(origin[0], soundscape::EventKind::Bloom);
        }
        Ok(accepted)
    }

    pub fn clear_runes(&mut self) -> bool {
        self.runes.clear()
    }

    pub fn paint_biome(
        &mut self,
        profile: biome_brush::Profile,
        x: u16,
        y: u16,
    ) -> Result<bool, WorldError> {
        let cell = self.cell(x, y).ok_or(WorldError::OutOfBounds)?;
        let receipt = biome_brush::transform(profile, cell).map_err(WorldError::BiomeRejected)?;
        if receipt.changed {
            if receipt.after.material != cell.material {
                let id = receipt.after.material as u16;
                self.atlas.apply_edit(i64::from(x), i64::from(y), id)?;
                self.paint_overrides.insert((x, y), id);
            }
            self.surface
                .set_cell(i32::from(x), i32::from(y), receipt.after)?;
            self.record_fx([x, y], world_fx::FxKind::Rune, 1, None);
            self.note_sound(x, soundscape::EventKind::Bloom);
        }
        Ok(receipt.changed)
    }

    pub fn tornadoes(&self) -> Option<&tornadoes::Tornadoes> {
        self.tornadoes.as_ref()
    }

    pub fn tornado_receipts(&self) -> impl ExactSizeIterator<Item = &tornadoes::StormReceipt> {
        self.tornado_receipts.iter()
    }

    pub fn cast_tornado(&mut self, spec: tornadoes::StormSpec) -> Result<u32, WorldError> {
        if let Some(storms) = self.tornadoes.as_mut() {
            return storms.cast(spec).map_err(WorldError::TornadoRejected);
        }
        let mut storms = tornadoes::Tornadoes::new_at(self.side, self.tick())
            .map_err(WorldError::TornadoRejected)?;
        let id = storms.cast(spec).map_err(WorldError::TornadoRejected)?;
        self.tornadoes = Some(storms);
        Ok(id)
    }

    fn step_tornadoes(&mut self, tick: u64) -> Result<(), WorldError> {
        let Some(storms) = self.tornadoes.as_ref() else {
            return Ok(());
        };
        let pulses = storms.claim(tick).map_err(WorldError::TornadoRejected)?;
        let mut impacts = Vec::with_capacity(pulses.len());
        let mut touched_actors = BTreeSet::new();
        let mut touched_tiles = BTreeSet::new();
        for pulse in pulses {
            let (x, y) = pulse.center;
            let actors: Vec<_> = self
                .bestiary
                .individuals()
                .map(|a| gales::GaleActor {
                    id: a.id,
                    kind: a.kind,
                    x: a.x,
                    y: a.y,
                })
                .collect();
            let plan = gales::plan(
                self.side,
                pulse.center,
                pulse.radius,
                pulse.spin,
                &actors,
                |x, y| self.cell(x, y),
            )
            .map_err(WorldError::GaleRejected)?;
            let mut impact = tornadoes::Impact {
                id: pulse.id,
                ..Default::default()
            };
            for contact in plan.contacts {
                if touched_actors.insert(contact.id) {
                    impact.stopped += 1;
                }
            }
            for hop in plan.moves {
                if !touched_actors.insert(hop.id) {
                    continue;
                }
                if self.relocate(hop.id, hop.to.0, hop.to.1).is_ok() {
                    impact.moved += 1;
                } else {
                    impact.stopped += 1;
                }
            }
            let r = i32::from(pulse.radius);
            let [cx, cy] = [i32::from(x), i32::from(y)];
            // Nearest first, with row then column as the stable tie breaker.
            let mut candidates = Vec::new();
            for dy in -r..=r {
                for dx in -r..=r {
                    let d2 = dx * dx + dy * dy;
                    if d2 <= r * r {
                        candidates.push((d2, cy + dy, cx + dx));
                    }
                }
            }
            candidates.sort_unstable();
            for (_, py, px) in candidates {
                let Some(mut tile) = self.surface.get_cell(px, py) else {
                    continue;
                };
                if !tile.material.is_flammable()
                    || tile.water_mu >= 50
                    || tile.lava_mu > 0
                    || (tile.vegetation_mu == 0 && tile.fuel_mu == 0)
                    || !touched_tiles.insert((px, py))
                {
                    continue;
                }
                let lost_vegetation = tile.vegetation_mu.min(36);
                let lost_fuel = tile.fuel_mu.min(12);
                tile.vegetation_mu -= lost_vegetation;
                tile.fuel_mu -= lost_fuel;
                self.surface.set_cell(px, py, tile)?;
                impact.damaged_cells += 1;
                impact.vegetation_lost += u32::from(lost_vegetation);
                impact.fuel_lost += u32::from(lost_fuel);
                if impact.damaged_cells == tornadoes::MAX_DAMAGED_CELLS {
                    break;
                }
            }
            impacts.push(impact);
        }
        let receipts = self
            .tornadoes
            .as_mut()
            .expect("tornado owner is retained through its tick")
            .finish(tick, &impacts)
            .map_err(WorldError::TornadoRejected)?;
        for r in receipts {
            if self.tornado_receipts.len() == tornadoes::RECEIPT_LIMIT {
                self.tornado_receipts.pop_front();
            }
            self.tornado_receipts.push_back(r);
        }
        Ok(())
    }

    /// Fictional terrain power; only actual cut tiles can scatter normal
    /// wildlife. No blast damage, death or effect on town, boss, field or
    /// mass-population owners. Existing Starfall is terrain-only.
    pub fn starfall_scatter(
        &mut self,
        x: u16,
        y: u16,
        shape: powers::BrushShape,
        radius: u8,
        intensity: powers::Intensity,
    ) -> Result<StarfallScatterReceipt, WorldError> {
        let mut struck = BTreeSet::new();
        let input = powers::PowerInput {
            tick: self.tick(),
            x,
            y,
            power: powers::Power::Starfall,
            direction: powers::Direction::North,
        };
        let terrain =
            powers::apply_starfall_observed(self, input, shape, radius, intensity, |tile, _cm| {
                struck.insert(tile);
            })?;
        let actors: Vec<_> = self
            .bestiary
            .individuals()
            .map(|a| gales::GaleActor {
                id: a.id,
                kind: a.kind,
                x: a.x,
                y: a.y,
            })
            .collect();
        let plan = gales::plan_scatter(self.side, (x, y), &struck, &actors, |x, y| self.cell(x, y))
            .map_err(WorldError::GaleRejected)?;
        let mut animals = GaleReceipt {
            moved: 0,
            stopped: plan.contacts.len() as u16,
            swept_contacts: plan
                .contacts
                .iter()
                .filter(|c| c.toi_permille.is_some())
                .count() as u16,
        };
        for hop in plan.moves {
            if self
                .bestiary
                .get(hop.id)
                .is_some_and(|a| (a.x, a.y) == hop.from)
                && self.relocate(hop.id, hop.to.0, hop.to.1).is_ok()
            {
                self.previous_animals.insert(hop.id, hop.from);
                animals.moved += 1;
            } else {
                animals.stopped += 1;
            }
        }
        self.record_fx([x, y], world_fx::FxKind::Cinder, terrain.changed, None);
        Ok(StarfallScatterReceipt {
            terrain,
            bowl_tiles: struck.len() as u16,
            animals,
        })
    }

    pub fn gale(
        &mut self,
        x: u16,
        y: u16,
        radius: u8,
        spin: gales::Spin,
    ) -> Result<GaleReceipt, WorldError> {
        let actors: Vec<_> = self
            .bestiary
            .individuals()
            .map(|a| gales::GaleActor {
                id: a.id,
                kind: a.kind,
                x: a.x,
                y: a.y,
            })
            .collect();
        let plan = gales::plan(self.side, (x, y), radius, spin, &actors, |x, y| {
            self.cell(x, y)
        })
        .map_err(WorldError::GaleRejected)?;
        let swept_contacts = plan
            .contacts
            .iter()
            .filter(|c| c.toi_permille.is_some())
            .count() as u16;
        let mut receipt = GaleReceipt {
            moved: 0,
            swept_contacts,
            stopped: plan.contacts.len() as u16,
        };
        for hop in plan.moves {
            if self
                .bestiary
                .get(hop.id)
                .is_some_and(|a| (a.x, a.y) == hop.from)
                && self.relocate(hop.id, hop.to.0, hop.to.1).is_ok()
            {
                receipt.moved += 1;
            } else {
                receipt.stopped = receipt.stopped.saturating_add(1);
            }
        }
        if receipt.moved > 0 || receipt.swept_contacts > 0 {
            self.record_fx(
                [x, y],
                world_fx::FxKind::Shock,
                receipt.moved + receipt.swept_contacts,
                None,
            );
        }
        Ok(receipt)
    }

    pub fn fx(&self) -> &world_fx::WorldFx {
        &self.fx
    }

    pub fn record_fx(
        &mut self,
        tile: [u16; 2],
        kind: world_fx::FxKind,
        changed: u16,
        caster: Option<u64>,
    ) {
        if changed == 0 || self.cell(tile[0], tile[1]).is_none() {
            return;
        }
        let serial = self.fx_serial;
        self.fx_serial = self.fx_serial.saturating_add(1);
        self.fx.observe(world_fx::FxReceipt {
            epoch: 1,
            tick: self.tick(),
            serial,
            tile,
            kind,
            changed,
            caster,
        });
    }

    pub fn population_report(&self) -> population::PopulationReport {
        self.population_report
    }

    pub fn populate(&mut self, requested: u16) -> Result<u16, WorldError> {
        if self.tick() != 0
            || requested == 0
            || self.population.is_some()
            || self.exotics.is_some()
            || self.field.is_some()
            || self.bestiary.individuals().len() != 0
        {
            return Err(WorldError::PopulationRejected(
                population::PopulationError::Capacity,
            ));
        }
        let mut records = population::Population::new(self.seed, self.side)
            .map_err(WorldError::PopulationRejected)?;
        let count = records
            .seed_from_surface(usize::from(requested), |x, y| self.cell(x, y))
            .map_err(WorldError::PopulationRejected)?;
        if count == 0 {
            return Err(WorldError::PopulationRejected(
                population::PopulationError::UnsafeHabitat,
            ));
        }
        self.population = Some(records);
        Ok(count as u16)
    }

    pub fn set_population_lod(
        &mut self,
        rx: u8,
        ry: u8,
        lod: population::Lod,
    ) -> Result<(), WorldError> {
        self.population
            .as_mut()
            .ok_or(WorldError::PopulationRejected(
                population::PopulationError::Bounds,
            ))?
            .set_region_lod(rx, ry, lod)
            .map_err(WorldError::PopulationRejected)
    }

    pub fn relocate(&mut self, id: u64, x: u16, y: u16) -> Result<(), WorldError> {
        if self.exotic_occupies(x, y) || self.field_occupies(x, y) {
            return Err(WorldError::TraitRejected(bestiary::BestiaryError::Occupied));
        }
        let cell = self.cell(x, y).ok_or(WorldError::OutOfBounds)?;
        self.bestiary
            .relocate(id, x, y, cell)
            .map_err(WorldError::TraitRejected)?;
        self.previous_animals.remove(&id);
        Ok(())
    }

    pub fn import_creature(&mut self, card: &[u8], x: u16, y: u16) -> Result<u64, WorldError> {
        if self.population.is_some() {
            return Err(WorldError::TraitRejected(bestiary::BestiaryError::Capacity));
        }
        if self.exotic_occupies(x, y) || self.field_occupies(x, y) {
            return Err(WorldError::TraitRejected(bestiary::BestiaryError::Occupied));
        }
        let cell = self.cell(x, y).ok_or(WorldError::OutOfBounds)?;
        let id = self
            .bestiary
            .import_eth1(card, x, y, cell)
            .map_err(WorldError::TraitRejected)?;
        if let Some(unit) = self.bestiary.get(id) {
            self.note_sound(
                x,
                soundscape::EventKind::Creature {
                    species: unit.kind as u32,
                    individual: id,
                },
            );
        }
        Ok(id)
    }

    /// A verified living lineage may charter one fungal town. This is a divine
    /// founding and does not clone, remove, or magically mutate the original.
    pub fn uplift(&mut self, id: u64, x: u16, y: u16) -> Result<u32, WorldError> {
        let cell = self.cell(x, y).ok_or(WorldError::OutOfBounds)?;
        let candidate = self
            .bestiary
            .can_uplift(id, x, y, cell)
            .map_err(WorldError::TraitRejected)?;
        if self.charters.contains_key(&candidate.lineage_id) {
            return Err(WorldError::CharterRejected);
        }
        let surface = &self.surface;
        let town = self
            .civilizations
            .found(civilizations::Culture::Mycelial, x, y, |x, y| {
                surface.get_cell(i32::from(x), i32::from(y))
            })
            .ok_or(WorldError::CharterRejected)?;
        self.charters.insert(candidate.lineage_id, town);
        self.note_sound(x, soundscape::EventKind::FoundSettlement);
        Ok(town)
    }

    pub fn extinction_events(&self) -> impl DoubleEndedIterator<Item = &(u64, bestiary::Kind)> {
        self.extinctions.iter()
    }

    pub fn animal_previous_tile(&self, id: u64) -> Option<(u16, u16)> {
        self.previous_animals.get(&id).copied()
    }
    pub fn previous_worker_tile(&self, worker: u32) -> Option<(u16, u16)> {
        self.previous_workers.get(&worker).copied()
    }
    pub fn previous_boat_tile(&self, crew: u32) -> Option<(u16, u16)> {
        self.previous_boats.get(&crew).copied()
    }

    pub fn exotic_previous_tile(&self, id: u32) -> Option<(u16, u16)> {
        self.previous_exotics.get(&id).copied()
    }

    pub fn calamities(&self) -> &calamities::Calamities {
        self.calamities.scene()
    }

    pub(crate) fn staged_calamities(&self) -> &calamity_tape::CalamityTape {
        &self.calamities
    }

    pub fn drive_calamity(&mut self, id: u32, dx: i8, dy: i8) -> Result<(), WorldError> {
        self.calamities
            .drive(id, dx, dy)
            .map_err(WorldError::CalamityRejected)
    }

    pub fn release_calamity(&mut self, id: u32) -> Result<(), WorldError> {
        self.calamities
            .release(id)
            .map_err(WorldError::CalamityRejected)
    }

    pub fn calamity_burst(&mut self, id: u32, dx: i8, dy: i8) -> Result<u16, WorldError> {
        if self.ruleset != Ruleset::V020 {
            return Err(WorldError::RulesetMismatch);
        }
        let count = self
            .calamities
            .burst(id, dx, dy)
            .map_err(WorldError::CalamityRejected)?;
        if count > 0 {
            if let Some((x, kind)) = self
                .calamities()
                .encounters()
                .iter()
                .find(|event| event.boss.id == id)
                .map(|event| {
                    let kind = match event.kind {
                        calamities::CalamityKind::Flintskitter => soundscape::EventKind::FlintBurst,
                        calamities::CalamityKind::Cindercoil => soundscape::EventKind::CinderBurst,
                    };
                    (event.boss.x, kind)
                })
            {
                // Use the same fractional native world position as the
                // accepted formation, not the touch target or map center.
                self.note_sound_at_world_x(x, kind);
            }
        }
        Ok(count)
    }

    pub fn apply_magma_vent(
        &mut self,
        x: u16,
        y: u16,
        shape: powers::BrushShape,
        radius: u8,
        intensity: powers::Intensity,
    ) -> Result<powers::PowerReceipt, WorldError> {
        if self.ruleset != Ruleset::V020 {
            return Err(WorldError::RulesetMismatch);
        }
        powers::apply_magma_vent(self, x, y, shape, radius, intensity)
    }

    pub fn summon(
        &mut self,
        kind: calamities::CalamityKind,
        x: u16,
        y: u16,
    ) -> Result<u32, WorldError> {
        let surface = &self.surface;
        let id = self
            .calamities
            .summon(kind, x, y, |x, y| {
                surface.get_cell(i32::from(x), i32::from(y))
            })
            .map_err(WorldError::CalamityRejected)?;
        self.note_sound(x, soundscape::EventKind::Conflict);
        Ok(id)
    }

    pub fn ward(&mut self, id: u32, x: u16, y: u16) -> Result<u16, WorldError> {
        let hit = self
            .calamities
            .strike(id, x, y)
            .map_err(WorldError::CalamityRejected)?;
        self.note_sound(x, soundscape::EventKind::Conflict);
        if hit > 0.0 {
            self.record_fx([x, y], world_fx::FxKind::Shock, 1, Some(u64::from(id)));
        }
        Ok((hit * 10.0).round() as u16)
    }

    pub fn cast_affliction(
        &mut self,
        id: u64,
        effect: bestiary::AfflictionEffect,
    ) -> Result<(), WorldError> {
        let x = self
            .bestiary
            .get(id)
            .ok_or(WorldError::TraitRejected(
                bestiary::BestiaryError::MissingIndividual,
            ))?
            .x;
        self.bestiary
            .cast_affliction(id, effect)
            .map_err(WorldError::TraitRejected)?;
        self.note_sound(x, soundscape::EventKind::Bloom);
        Ok(())
    }

    pub fn civilizations(&self) -> &civilizations::Civilizations {
        &self.civilizations
    }

    pub fn decree(
        &mut self,
        a: u32,
        b: u32,
        kind: civilizations::Decree,
    ) -> Result<(), WorldError> {
        self.civilizations
            .decree(a, b, kind)
            .map_err(WorldError::DecreeRejected)
    }

    pub fn industry(&self) -> &industry::Industry {
        &self.industry
    }
    /// Forecast the next workshop check using current terrain and reserves,
    /// not simulated future income or a promise to spend.
    pub fn workshop_preview(&self, town_id: u32) -> Option<(u64, industry::WorkshopPreview)> {
        let town = self
            .civilizations
            .towns()
            .iter()
            .find(|t| t.id == town_id && t.residents > 0)?;
        let tick = (self.tick() / 8).checked_add(1)?.checked_mul(8)?;
        let survey = industry::WorkshopSurvey::sample(town.x, town.y, |x, y| self.cell(x, y));
        Some((tick, self.industry.preview_next(tick, town, survey)))
    }

    pub fn craft_receipts(&self) -> &[industry::CraftReceipt] {
        &self.craft_receipts
    }

    pub fn footbridges(&self) -> Option<&footbridges::Footbridges> {
        self.bridges.as_ref()
    }

    pub fn footbridge_sponsor(
        &self,
        wet: (u16, u16),
        axis: footbridges::BridgeAxis,
    ) -> Option<u32> {
        let [a, b] = (footbridges::Footbridge {
            id: 0,
            spec: footbridges::BridgeSpec { town: 0, wet, axis },
        })
        .banks()?;
        [a, b]
            .into_iter()
            .filter_map(|(x, y)| self.civilizations.owner_at(x, y))
            .filter_map(|id| self.civilizations.towns().iter().find(|t| t.id == id))
            .min_by_key(|t| (t.wood < FOOTBRIDGE_WOOD, t.id))
            .map(|t| t.id)
    }

    pub fn bridge_live(&self, selected: footbridges::Footbridge) -> bool {
        let Some(bridges) = self.footbridges() else {
            return false;
        };
        let Some([a, _]) = selected.banks() else {
            return false;
        };
        bridges.bridges().contains(&selected)
            && bridges.allows(
                a,
                selected.spec.wet,
                |x, y| self.cell(x, y),
                |c| self.civilizations.bridge_bank_ok(selected.spec.town, c),
            )
    }

    pub fn build_footbridge(&mut self, spec: footbridges::BridgeSpec) -> Result<u32, WorldError> {
        use footbridges::{BridgeError, Footbridges};
        let mut staged = match &self.bridges {
            Some(value) => value.clone(),
            None => Footbridges::new(self.side).map_err(WorldError::FootbridgeRejected)?,
        };
        let plan = staged
            .plan(
                spec,
                |x, y| self.cell(x, y),
                |c| self.civilizations.bridge_bank_ok(spec.town, c),
            )
            .map_err(WorldError::FootbridgeRejected)?;
        let banks = footbridges::Footbridge { id: 0, spec }
            .banks()
            .ok_or(WorldError::FootbridgeRejected(BridgeError::Boundary))?;
        let id = staged
            .commit(plan, || {
                self.civilizations.try_pay_footbridge(spec.town, banks)
            })
            .map_err(WorldError::FootbridgeRejected)?;
        self.bridges = Some(staged);
        Ok(id)
    }

    pub fn launch_bridge_caravan(
        &mut self,
        origin: u32,
        destination: u32,
        bridge: u32,
    ) -> Result<u32, WorldError> {
        let bridges = self.bridges.as_ref().ok_or(WorldError::FootbridgeRejected(
            footbridges::BridgeError::InvalidBinding,
        ))?;
        let surface = &self.surface;
        let id = self
            .civilizations
            .launch_bridged_caravan(origin, destination, bridge, bridges, |x, y| {
                surface.get_cell(i32::from(x), i32::from(y))
            })
            .map_err(WorldError::CaravanRejected)?;
        self.bridged_caravans.insert(id, bridge);
        Ok(id)
    }

    pub fn road_trails(&self) -> Option<&road_traffic::RoadTraffic> {
        self.trails.as_ref()
    }

    pub fn cast_wardglint(
        &mut self,
        request: wardglint::Request,
    ) -> Result<wardglint::Plan, WorldError> {
        let surface = &self.surface;
        self.civilizations
            .wardglint(request, |x, y| surface.get_cell(i32::from(x), i32::from(y)))
            .map_err(WorldError::WardglintRejected)
    }

    pub fn launch_caravan(&mut self, origin: u32, destination: u32) -> Result<u32, WorldError> {
        let surface = &self.surface;
        self.civilizations
            .launch_caravan(origin, destination, |x, y| {
                surface.get_cell(i32::from(x), i32::from(y))
            })
            .map_err(WorldError::CaravanRejected)
    }

    pub fn cancel_caravan(&mut self, id: u32) -> Result<(), WorldError> {
        if self.civilizations.cancel_caravan(id) {
            Ok(())
        } else {
            Err(WorldError::CaravanNotCancellable)
        }
    }

    pub fn voyage_preview(
        &self,
        origin: u32,
        destination: u32,
        purpose: civilizations::VoyagePurpose,
    ) -> civilizations::VoyagePreview {
        self.civilizations
            .voyage_preview(origin, destination, purpose, |x, y| self.cell(x, y))
    }

    pub fn launch_voyage(&mut self, origin: u32, destination: u32) -> Result<(), WorldError> {
        let surface = &self.surface;
        self.civilizations
            .launch_voyage(origin, destination, |x, y| {
                surface.get_cell(i32::from(x), i32::from(y))
            })
            .map_err(WorldError::VoyageRejected)
    }

    pub fn launch_supply(&mut self, origin: u32, destination: u32) -> Result<(), WorldError> {
        let surface = &self.surface;
        self.civilizations
            .launch_supply(origin, destination, |x, y| {
                surface.get_cell(i32::from(x), i32::from(y))
            })
            .map_err(WorldError::VoyageRejected)
    }

    pub fn launch_raid(&mut self, origin: u32, destination: u32) -> Result<(), WorldError> {
        let surface = &self.surface;
        self.civilizations
            .launch_raid(origin, destination, |x, y| {
                surface.get_cell(i32::from(x), i32::from(y))
            })
            .map_err(WorldError::VoyageRejected)
    }

    pub fn launch_siege(&mut self, origin: u32, destination: u32) -> Result<(), WorldError> {
        if self.ruleset != Ruleset::V020 {
            return Err(WorldError::RulesetMismatch);
        }
        let surface = &self.surface;
        self.civilizations
            .launch_siege(origin, destination, |x, y| {
                surface.get_cell(i32::from(x), i32::from(y))
            })
            .map_err(WorldError::VoyageRejected)?;
        // The successful paid departure has a real origin, not a viewport
        // center or a prediction. Cue state is presentation-only.
        if let Some(x) = self
            .civilizations
            .towns()
            .iter()
            .find(|town| town.id == origin)
            .map(|town| town.x)
        {
            self.note_sound(x, soundscape::EventKind::SiegeLaunched);
        }
        Ok(())
    }

    pub fn edit_trait(&mut self, id: u64, slot: u8, value_permille: u16) -> Result<(), WorldError> {
        self.bestiary
            .edit_trait(id, slot, value_permille)
            .map_err(WorldError::TraitRejected)
    }

    // New arrivals bring a handful of households. Good food and shelter
    // support larger groups. The roll belongs to the site, never to the UI.
    fn founding_band(&self, x: u16, y: u16) -> usize {
        let mut shelter = 0;
        for v in y.saturating_sub(2)..=y.saturating_add(2) {
            for u in x.saturating_sub(2)..=x.saturating_add(2) {
                if self.cell(u,v).is_some_and(|c| c.water_mu <= 32 && !c.burning
                    && c.vegetation_mu >= 120 && c.lava_mu == 0) {
                    shelter += 1;
                }
            }
        }
        let key = self.seed() ^ 0x9bf2_5dd1_8651_28fd ^ (u64::from(y) << 16) ^ u64::from(x);
        let roll = (key ^ (key >> 29)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        3 + (roll >> 62) as usize + usize::from(shelter >= 13)
    }

    pub fn found(&mut self, culture: civilizations::Culture, x: u16, y: u16) -> Option<u32> {
        if !self.founding_cultures().contains(&culture) {
            return None;
        }
        if !dominion::Plan::vacant(self, x, y) {
            return None;
        }
        let surface = &self.surface;
        let band = if self.preset.is_forged() && self.is_frontier() && self.tick() == 0 {
            self.founding_band(x, y)
        } else if self.is_frontier() { 5 } else { 3 };
        let id = self.civilizations.found_band(culture, x, y, band, |x, y| {
            surface.get_cell(i32::from(x), i32::from(y))
        })?;
        self.note_sound(x, soundscape::EventKind::FoundSettlement);
        Some(id)
    }

    pub fn spawn(
        &mut self,
        kind: bestiary::Kind,
        x: u16,
        y: u16,
    ) -> Result<u64, bestiary::BestiaryError> {
        let cell = self.cell(x, y).ok_or(bestiary::BestiaryError::Bounds)?;
        if self.population.is_some() {
            return Err(bestiary::BestiaryError::Capacity);
        }
        if self.exotic_occupies(x, y) || self.field_occupies(x, y) {
            return Err(bestiary::BestiaryError::Occupied);
        }
        let id = self.bestiary.spawn(kind, x, y, cell)?;
        self.note_sound(
            x,
            soundscape::EventKind::Creature {
                species: kind as u32,
                individual: id,
            },
        );
        Ok(id)
    }

    pub fn take_sound_events(&mut self) -> Vec<soundscape::SoundEvent> {
        self.sounds.drain(..).collect()
    }

    fn note_sound(&mut self, x: u16, kind: soundscape::EventKind) {
        self.note_sound_at_world_x(f32::from(x) + 0.5, kind);
    }

    fn note_sound_at_world_x(&mut self, x: f32, kind: soundscape::EventKind) {
        if !x.is_finite() {
            return;
        }
        let id = self.next_sound_id;
        self.next_sound_id = self.next_sound_id.saturating_add(1);
        if self.sounds.len() >= soundscape::MAX_EVENTS {
            self.sounds.pop_front();
        }
        let pan = (x / f32::from(self.side) * 2.0 - 1.0).clamp(-1.0, 1.0);
        self.sounds.push_back(soundscape::SoundEvent {
            at_ms: 0,
            id,
            pan,
            kind,
        });
    }

    fn exotic_occupies(&self, x: u16, y: u16) -> bool {
        self.exotics
            .as_ref()
            .is_some_and(|population| population.individuals().any(|a| a.x == x && a.y == y))
    }

    pub fn side(&self) -> u16 {
        self.side
    }
    pub fn tick(&self) -> u64 {
        self.clock.world_tick()
    }
    pub fn cell(&self, x: u16, y: u16) -> Option<EntropyCell> {
        self.surface.get_cell(i32::from(x), i32::from(y))
    }

    /// Host telemetry affects presentation policy, never simulation ticks or saves.
    pub fn presentation_budget(
        &mut self,
        now_us: u64,
        host: Option<HostTelemetryInput>,
    ) -> AegisBudgetDecision {
        self.governor
            .evaluate(now_us, host, 0, self.surface.tracked_bytes() as u64)
    }

    pub fn apply(&mut self, input: Input) -> Result<(), WorldError> {
        if input.tick != self.tick() {
            return Err(WorldError::InvalidTick);
        }
        let Some(mut c) = self.cell(input.x, input.y) else {
            return Err(WorldError::OutOfBounds);
        };
        let old = c;
        match input.tool {
            Tool::Raise => c.elevation_cm = c.elevation_cm.saturating_add(120).min(6_000),
            Tool::Lower => c.elevation_cm = c.elevation_cm.saturating_sub(120).max(-6_000),
            Tool::Rain => {
                c.water_mu = c.water_mu.saturating_add(480).min(32_000);
            }
            Tool::Quench => {
                c.water_mu = c.water_mu.saturating_add(700).min(32_000);
                c.burning = false;
                c.temp_d10 = c.temp_d10.min(250);
            }
            Tool::Ignite => {
                if c.material.is_flammable() && c.fuel_mu > 0 && c.water_mu < 50 {
                    c.temp_d10 = c.temp_d10.max(2_500);
                    c.burning = true;
                }
            }
            Tool::Lava => {
                c.lava_mu = c.lava_mu.saturating_add(480).min(32_000);
                // A cast can land on the last tick of a private tail. The
                // next anchor must be valid before the surface can cool.
                // Keep the original heat on every historical recipe.
                let heat = if self.preset.is_forged() { 8_000 } else { 11_000 };
                c.temp_d10 = c.temp_d10.max(heat);
            }
            Tool::Bloom | Tool::Blight => {
                if c.material.is_flammable() && c.water_mu == 0 && c.lava_mu == 0 {
                    let channel = if input.tool == Tool::Bloom { 2 } else { 3 };
                    self.surface.inject_field(
                        i32::from(input.x),
                        i32::from(input.y),
                        channel,
                        850,
                    )?;
                    if c.influence_fields[channel] < 1000 {
                        let effect = if input.tool == Tool::Bloom {
                            soundscape::EventKind::Bloom
                        } else {
                            soundscape::EventKind::Blight
                        };
                        self.note_sound(input.x, effect);
                        self.record_fx([input.x, input.y], world_fx::FxKind::Rune, 1, None);
                    }
                }
                return Ok(());
            }
            Tool::Paint(material) => {
                if material == EntropyMaterial::Air
                    || !matches!(
                        material,
                        EntropyMaterial::Soil
                            | EntropyMaterial::Timber
                            | EntropyMaterial::Sand
                            | EntropyMaterial::Stone
                    )
                {
                    return Err(WorldError::UnsupportedMaterial);
                }
                let id = material as u16;
                self.atlas
                    .apply_edit(i64::from(input.x), i64::from(input.y), id)?;
                self.paint_overrides.insert((input.x, input.y), id);
                c.material = material;
                let fertile = material.is_flammable();
                c.vegetation_mu = if fertile { 150 } else { 0 };
                c.fuel_mu = if fertile { 350 } else { 0 };
                c.burning = false;
            }
        }
        self.surface
            .set_cell(i32::from(input.x), i32::from(input.y), c)?;
        if c != old {
            self.annals.note_edit(input);
            use soundscape::EventKind as E;
            let effect = match input.tool {
                Tool::Rain | Tool::Quench => E::Water,
                Tool::Ignite => E::Ignite,
                Tool::Lava => E::Eruption,
                _ => E::Terrain,
            };
            self.note_sound(input.x, effect);
            let fx = match effect {
                E::Water => world_fx::FxKind::Splash,
                E::Ignite | E::Eruption => world_fx::FxKind::Cinder,
                _ => world_fx::FxKind::Shock,
            };
            self.record_fx([input.x, input.y], fx, 1, None);
        }
        Ok(())
    }

    pub fn painted_material(&self, x: u16, y: u16) -> Option<u16> {
        self.paint_overrides.get(&(x, y))?;
        self.atlas
            .sample_authoritative(i64::from(x), i64::from(y))
            .ok()
    }

    // Graze and decay share the same plant mass that workers can harvest.
    // A rotating strip of the map grows existing cover only. Empty ground
    // needs a nearby source. No animal can be created by this pass.
    fn forage_cycle(&mut self, tick: u64) -> Result<(), WorldError> {
        for (x, y, change) in self.bestiary.forage() {
            let Some(mut c) = self.cell(x,y) else {continue};
            if c.burning || c.lava_mu > 0 {continue;}
            c.vegetation_mu = (i32::from(c.vegetation_mu) + i32::from(change)).clamp(0,1000) as u16;
            if change < 0 { c.fuel_mu = c.fuel_mu.min(c.vegetation_mu/2); }
            self.surface.set_cell(i32::from(x), i32::from(y), c)?;
        }
        let n = self.side;
        for y in ((tick % 32) as u16..n).step_by(32) {
            for x in 0..n {
                let Some(mut c) = self.cell(x,y) else {continue};
                if c.burning || c.lava_mu > 0 || c.ice_mu > 0 || !(20..=380).contains(&c.temp_d10) {continue;}
                let aquatic = c.water_mu >= 180;
                let limit = if aquatic && c.water_mu <= 760 {
                    ((761-c.water_mu)/4) as u16
                } else if c.water_mu <= 32 && c.material == eidolith::entropy::EntropyMaterial::Soil {
                    c.soil_moisture_mu.min(800)
                } else {continue};
                if limit < 40 || c.vegetation_mu >= limit { continue; }
                if c.vegetation_mu == 0 && ![(x.wrapping_sub(1),y),(x+1,y),(x,y.wrapping_sub(1)),(x,y+1)]
                    .into_iter().any(|(i,j)| i<n && j<n && self.cell(i,j).is_some_and(|v|
                        (v.water_mu>=180)==aquatic && v.vegetation_mu>=60)) {continue;}
                let rate = if tick/96%4 == 3 {1} else {3 + limit/120};
                c.vegetation_mu = limit.min(c.vegetation_mu + rate);
                self.surface.set_cell(i32::from(x),i32::from(y),c)?;
            }
        }
        Ok(())
    }

    pub fn advance(&mut self) -> Result<(), WorldError> {
        self.nexus.check_thread_affinity()?;
        // Close the current tick only after all of its commands have been applied.
        self.close_chronicle_tick();
        let age = self.age;
        age.apply_age(self)?;
        self.biome_creep.step(&mut self.surface)?;
        self.runes
            .tick(&mut self.surface, true)
            .map_err(WorldError::RuneRejected)?;
        let next_tick = self.tick().checked_add(1).ok_or(WorldError::InvalidTick)?;
        let plan = self
            .mire
            .plan_step(next_tick, |x, y| self.cell(x, y))
            .map_err(WorldError::MireRejected)?;
        for ((x, y), cell) in plan.edits {
            self.surface.set_cell(i32::from(x), i32::from(y), cell)?;
        }
        self.mire = plan.next;
        self.step_skyfronts(next_tick)?;
        self.surface.step_tick(None)?;
        if self.ruleset == Ruleset::V020 {
            let _ = powers::step_magma_reactions(self)?;
        }
        self.clock.step_tick(None)?;
        let tick = self.tick();
        if self.age_cycle.is_some_and(|due| tick >= due) {
            let next = powers::Age::ALL[(self.age() as usize + 1) % powers::Age::ALL.len()];
            self.set_age(tick, next)?;
        }

        let surface = &self.surface;
        if let Some(records) = self.population.as_mut() {
            self.population_report =
                records.step(tick, |x, y| surface.get_cell(i32::from(x), i32::from(y)));
        }
        let exotic_sites: BTreeSet<_> = self
            .exotics
            .iter()
            .flat_map(exotics::ExtraFauna::individuals)
            .map(|a| (a.x, a.y))
            .collect();
        let field_sites: BTreeSet<_> = self
            .field
            .iter()
            .flat_map(field_specimens::FieldSpecimens::individuals)
            .map(field_specimens::FieldSpecimen::tile)
            .collect();
        self.previous_animals = self
            .bestiary
            .individuals()
            .map(|a| (a.id, (a.x, a.y)))
            .collect();
        let bestiary_tick = self.bestiary.step(tick, |x, y| {
            if exotic_sites.contains(&(x, y)) || field_sites.contains(&(x, y)) {
                None
            } else {
                surface.get_cell(i32::from(x), i32::from(y))
            }
        });
        if let Some(registry) = self.exotics.as_mut() {
            self.previous_exotics = registry.individuals().map(|a| (a.id, (a.x, a.y))).collect();
            let core_sites: BTreeSet<_> = self.bestiary.individuals().map(|a| (a.x, a.y)).collect();
            registry.step(tick, |x, y| {
                if core_sites.contains(&(x, y)) || field_sites.contains(&(x, y)) {
                    None
                } else {
                    surface.get_cell(i32::from(x), i32::from(y))
                }
            });
        }
        if let Some(field) = self.field.as_mut() {
            let occupied: BTreeSet<_> = self
                .bestiary
                .individuals()
                .map(|a| (a.x, a.y))
                .chain(
                    self.exotics
                        .iter()
                        .flat_map(exotics::ExtraFauna::individuals)
                        .map(|a| (a.x, a.y)),
                )
                .collect();
            let report = field
                .step(
                    tick,
                    |x, y| surface.get_cell(i32::from(x), i32::from(y)),
                    |x, y| occupied.contains(&(x, y)),
                )
                .map_err(WorldError::FieldRejected)?;
            self.field_previous = report.moves.into_iter().map(|m| (m.id, m.from)).collect();
        }
        if self.preset.is_forged() {
            self.forage_cycle(tick)?;
        }
        self.step_tornadoes(tick)?;
        for kind in bestiary_tick.extinctions {
            if self.extinctions.len() >= 24 {
                self.extinctions.pop_front();
            }
            self.extinctions.push_back((tick, kind));
        }
        let civic_brains = {
            self.previous_workers = self
                .civilizations
                .workers()
                .iter()
                .filter(|worker| worker.hp > 0)
                .map(|worker| (worker.id, (worker.x, worker.y)))
                .collect();
            self.previous_boats = self
                .civilizations
                .voyages()
                .iter()
                .map(|v| (v.passenger, v.position))
                .collect();
            self.prune_farmhands();
            let districts = dominion::Plan::for_tick(self, tick);
            let terrain = std::cell::RefCell::new(&mut self.surface);
            let industry = &self.industry;
            let bridge_paths = self
                .bridges
                .as_ref()
                .filter(|_| !self.bridged_caravans.is_empty())
                .map(|bridges| (bridges, &self.bridged_caravans));
            let trails = &mut self.trails;
            let side = self.side;
            let mut road_error = None;
            let plots = self.crops.as_ref();
            let orders = &self.farmhands;
            let council = self
                .civic_rendezvous
                .filter(|a| self.civic_expansion && a.last_tick >= tick);
            let brains = self.civilizations.step_with_districts(
                tick,
                districts.as_ref(),
                |x, y| terrain.borrow().get_cell(i32::from(x), i32::from(y)),
                |id| industry.equipment(id),
                |x, y, job, units| harvest_real(&mut terrain.borrow_mut(), x, y, job, units),
                |from, to| {
                    if trails.is_none() {
                        match road_traffic::RoadTraffic::new(side) {
                            Ok(value) => *trails = Some(value),
                            Err(error) => road_error = Some(error),
                        }
                    }
                    if let Some(trails) = trails {
                        if let Err(error) = trails.observe(from, to, tick) {
                            road_error = Some(error);
                        }
                    }
                },
                bridge_paths,
                |town, worker| {
                    use civilizations::CivicWorkOrder;
                    let farm = orders
                        .get(&town)
                        .filter(|o| o.worker == worker)
                        .and_then(|o| {
                            plots?
                                .plots()
                                .iter()
                                .find(|p| p.id() == o.plot && p.town() == town)
                        });
                    if let Some(plot) = farm {
                        Some(CivicWorkOrder::Farmhand(plot.tile()))
                    } else if council.is_some_and(|a| a.source == town && a.worker == worker) {
                        Some(CivicWorkOrder::CouncilRendezvous)
                    } else {
                        None
                    }
                },
            );
            let civ = &self.civilizations;
            self.bridged_caravans
                .retain(|id, _| civ.caravans().iter().any(|caravan| caravan.id == *id));
            if let Some(error) = road_error {
                return Err(WorldError::RoadTrafficRejected(error));
            }
            brains
        };
        self.step_settlers(tick)?;
        self.step_crops(tick)?;
        self.prune_farmhands();
        self.sow_valley_fields(tick);
        if tick % 8 == 0 {
            for town in self.civilizations.towns().to_vec() {
                let survey = industry::WorkshopSurvey::sample(town.x, town.y, |x, y| {
                    self.surface.get_cell(i32::from(x), i32::from(y))
                });
                let civ = &mut self.civilizations;
                if let industry::CraftOutcome::Completed(receipt) =
                    self.industry.advance(tick, &town, survey, |id, stores| {
                        civ.try_debit_industry(id, stores)
                    })
                {
                    let leader = civ.leader(town.id).map_or(0, |l| l.worker_id);
                    civ.record_decision(
                        town.id,
                        0,
                        civilizations::CivicDecisionKind::CompletedWorkshop,
                        leader,
                        u32::from(receipt.tier as u8),
                    );
                    self.craft_receipts.push(receipt);
                    self.note_sound(town.x, soundscape::EventKind::Terrain);
                }
            }
        }
        let defenders: Vec<calamities::DefenderTarget> = self
            .civilizations
            .workers()
            .iter()
            .filter(|w| {
                w.hp > 0
                    && !self.civilizations.worker_away(w.id)
                    && (w.job == civilizations::Job::Patrol || self.civilizations.is_fortified(w.town))
            })
            .map(|w| calamities::DefenderTarget {
                worker_id: w.id,
                town: w.town,
                x: f32::from(w.x) + 0.5,
                y: f32::from(w.y) + 0.5,
                radius: 0.42,
            })
            .collect();
        let surface = &self.surface;
        if self.ruleset == Ruleset::V020 {
            let defender_hits = self.calamities.step_with_defenders(
                tick,
                |x, y| surface.get_cell(i32::from(x), i32::from(y)),
                &defenders,
            );
            for hit in defender_hits {
                if self
                    .civilizations
                    .apply_calamity_hit(hit.worker_id, hit.damage, hit.boss_id)
                {
                    self.note_sound(0, soundscape::EventKind::Conflict);
                }
            }
            if tick % 4 == 0 && !self.calamities().encounters().is_empty() {
                let candidates: Vec<_> = self
                    .civilizations
                    .workers()
                    .iter()
                    .filter_map(|w| {
                        if w.hp == 0 || self.civilizations.worker_away(w.id) {
                            return None;
                        }
                        let fortified = self.civilizations.is_fortified(w.town);
                        if !fortified && w.job != civilizations::Job::Patrol {
                            return None;
                        }
                        let attack = self
                            .civilizations
                            .towns()
                            .iter()
                            .find(|t| t.id == w.town)?
                            .culture
                            .traits()
                            .attack;
                        let range = if fortified { 10 } else { 5 };
                        Some((w.id, w.x, w.y, attack, range))
                    })
                    .collect();
                if let Some((boss_id, wx, wy, dealt)) =
                    self.calamities.best_defender_strike(&candidates)
                {
                    if dealt > 0.0 {
                        self.record_fx(
                            [wx, wy],
                            world_fx::FxKind::Shock,
                            1,
                            Some(u64::from(boss_id)),
                        );
                        self.note_sound(wx, soundscape::EventKind::Conflict);
                    }
                }
            }
        } else {
            self.calamities
                .step(tick, |x, y| surface.get_cell(i32::from(x), i32::from(y)));
        }
        // Ignition requests come from the engine's projectile outcome or expiry,
        // not from a guessed render position. Limit max per authoritative tick.
        let effects: Vec<_> = self
            .calamities()
            .terrain_reactions()
            .iter()
            .take(16)
            .copied()
            .collect();
        for e in effects {
            use eidolith::projectiles::TerrainReactionKind::{Ignite, ScorchBlast};
            if !matches!(e.kind, Ignite | ScorchBlast) {
                continue;
            }
            if let (Ok(x), Ok(y)) = (u16::try_from(e.tile_x), u16::try_from(e.tile_y)) {
                if self.cell(x, y).is_some() {
                    self.apply(Input {
                        tick,
                        x,
                        y,
                        tool: Tool::Ignite,
                    })?;
                }
            }
        }
        let _ = self.consider_civic_expansion(tick);
        if self.is_frontier() {
            self.advance_realms(tick);
        }
        use civilizations::EventKind as C;
        use soundscape::EventKind as E;
        let cues: Vec<_> = self
            .civilizations
            .events()
            .rev()
            .take_while(|e| e.tick == tick)
            .filter_map(|e| {
                let sound = match e.kind {
                    C::Trade => E::Trade,
                    C::War | C::Strike => E::Conflict,
                    _ => return None,
                };
                let place = self.civilizations.towns().iter().find(|t| t.id == e.town)?;
                Some((place.x, sound))
            })
            .take(8)
            .collect();
        for (x, cue) in cues.into_iter().rev() {
            self.note_sound(x, cue);
        }
        let digest = self.surface.state_hash()
            ^ self.clock.state_hash()
            ^ self.civilizations.finish_step_hash(civic_brains)
            ^ self.calamities().state_hash();
        self.nexus.advance_tick(digest)?;
        self.last_nexus_digest = Some(digest);
        Ok(())
    }

    /// Experimental cursor. This does not contain the independent gameplay owners.
    pub fn staged_nexus_cursor(
        &self,
    ) -> Result<nexus_cursor::NexusCursor, nexus_cursor::CursorError> {
        nexus_cursor::NexusCursor::capture(
            &self.nexus,
            self.seed,
            self.side,
            self.tick(),
            self.last_nexus_digest,
        )
    }

    /// Canonical replay snapshot. This is not yet a public save/import format.
    pub fn canonical_bytes(&self) -> Result<Vec<u8>, WorldError> {
        let mut out = b"ABR2".to_vec();
        out.extend_from_slice(&self.seed.to_le_bytes());
        out.extend_from_slice(&self.side.to_le_bytes());
        out.push(match self.preset {
            Preset::Continents => 0,
            Preset::Archipelago => 1,
            Preset::Ring => 2,
            Preset::BoxWorld => 3,
            Preset::Wasteland => 4,
            Preset::Custom => 5,
            Preset::Watershed => 6,
            Preset::ShatteredSeas => 7,
            Preset::DrownedCrown => 8,
            Preset::WanderingContinents => 9,
            Preset::RiverKingdoms => 10,
            Preset::RiftCoast => 11,
            Preset::Emberlands => 12,
            Preset::BlankCanvas => 13,
        });
        out.extend_from_slice(&self.tick().to_le_bytes());
        out.extend_from_slice(&self.age.encode());
        out.extend_from_slice(&self.biome_creep.substrate_hash().to_le_bytes());
        out.extend_from_slice(&self.civilizations.state_hash().to_le_bytes());
        out.extend_from_slice(&self.calamities().state_hash().to_le_bytes());
        out.extend_from_slice(&(self.charters.len() as u16).to_le_bytes());
        for (&lineage, &town) in &self.charters {
            out.extend_from_slice(&lineage.to_le_bytes());
            out.extend_from_slice(&town.to_le_bytes());
        }
        out.extend_from_slice(&(self.craft_receipts.len() as u16).to_le_bytes());
        for receipt in &self.craft_receipts {
            out.extend_from_slice(&receipt.encode());
        }
        for payload in [
            self.surface.encode_ent1()?,
            self.clock.encode_chr1()?,
            self.bestiary.encode(),
            self.population
                .as_ref()
                .map_or_else(Vec::new, population::Population::encode),
            self.runes.encode(),
            self.exotics
                .as_ref()
                .map_or_else(Vec::new, exotics::ExtraFauna::encode),
        ] {
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&payload);
        }
        out.extend_from_slice(&(self.paint_overrides.len() as u32).to_le_bytes());
        for (&(x, y), material) in &self.paint_overrides {
            out.extend_from_slice(&x.to_le_bytes());
            out.extend_from_slice(&y.to_le_bytes());
            out.extend_from_slice(&material.to_le_bytes());
        }
        if !self.age_changes.is_empty() {
            out.extend_from_slice(b"AGES");
            out.push(self.age_changes.len() as u8);
            for event in &self.age_changes {
                out.extend_from_slice(&event.tick.to_le_bytes());
                out.push(event.previous as u8);
                out.push(event.next as u8);
            }
        }
        if self.mire.cells().next().is_some() {
            let bytes = self.mire.encode();
            out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&bytes);
        }
        if let Some(field) = self.field.as_ref() {
            let bytes = field.encode();
            out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&bytes);
        }
        if let Some(state) = self.settlers.as_ref() {
            let bytes = state.encode();
            out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&bytes);
            out.push(self.settler_receipts.len() as u8);
            for (r, town) in &self.settler_receipts {
                out.extend_from_slice(&r.id.to_le_bytes());
                out.extend_from_slice(&r.tick.to_le_bytes());
                out.extend_from_slice(&r.tile.0.to_le_bytes());
                out.extend_from_slice(&r.tile.1.to_le_bytes());
                out.extend([r.culture as u8, r.kind as u8]);
                out.extend_from_slice(&town.unwrap_or_default().to_le_bytes());
            }
        }
        if let Some(plots) = self.crops.as_ref() {
            let bytes = plots.encode();
            out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&bytes);
            out.push(self.crop_receipts.len() as u8);
            for r in &self.crop_receipts {
                out.extend_from_slice(&r.id.to_le_bytes());
                out.extend_from_slice(&r.tick.to_le_bytes());
                out.extend_from_slice(&r.town.to_le_bytes());
                out.extend_from_slice(&r.tile.0.to_le_bytes());
                out.extend_from_slice(&r.tile.1.to_le_bytes());
                out.push(r.event as u8);
                out.extend_from_slice(&r.food.to_le_bytes());
            }
        }
        if let Some(tick) = self.age_cycle {
            out.extend_from_slice(b"CYCL");
            out.extend_from_slice(&tick.to_le_bytes());
        }
        if let Some(fronts) = self.skyfronts.as_ref() {
            let bytes = fronts.encode();
            out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&bytes);
        }
        if let Some(storms) = self.tornadoes() {
            let bytes = storms.encode();
            out.extend_from_slice(b"TWND");
            out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&bytes);
            out.push(self.tornado_receipts.len() as u8);
            for r in &self.tornado_receipts {
                out.extend_from_slice(&r.tick.to_le_bytes());
                out.extend_from_slice(&r.pulse.id.to_le_bytes());
                out.extend_from_slice(&r.pulse.center.0.to_le_bytes());
                out.extend_from_slice(&r.pulse.center.1.to_le_bytes());
                out.extend_from_slice(&[
                    r.pulse.spin as u8,
                    r.pulse.radius,
                    match r.pulse.end {
                        None => 0,
                        Some(tornadoes::EndReason::Spent) => 1,
                        Some(tornadoes::EndReason::Boundary) => 2,
                    },
                ]);
                out.extend_from_slice(&r.impact.moved.to_le_bytes());
                out.extend_from_slice(&r.impact.stopped.to_le_bytes());
                out.push(r.impact.damaged_cells);
                out.extend_from_slice(&r.impact.vegetation_lost.to_le_bytes());
                out.extend_from_slice(&r.impact.fuel_lost.to_le_bytes());
            }
        }
        if let Some(trails) = self.road_trails() {
            let bytes = trails.encode();
            out.extend_from_slice(b"TRAL");
            out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&bytes);
        }
        if let Some(bridges) = self.footbridges() {
            let bytes = bridges.encode();
            out.extend_from_slice(b"BFBR");
            out.extend_from_slice(&(bytes.len() as u16).to_le_bytes());
            out.extend_from_slice(&bytes);
            out.push(self.bridged_caravans.len() as u8);
            for (caravan, bridge) in &self.bridged_caravans {
                out.extend_from_slice(&caravan.to_le_bytes());
                out.extend_from_slice(&bridge.to_le_bytes());
            }
        }
        if let Some(migration) = self.civilizations.canonical_migration() {
            out.extend_from_slice(&migration);
        }
        if self.farmhand_history {
            out.extend_from_slice(b"FARM");
            out.push(self.farmhands.len() as u8);
            for (&town, order) in &self.farmhands {
                out.extend_from_slice(&town.to_le_bytes());
                out.extend_from_slice(&order.plot.to_le_bytes());
                out.extend_from_slice(&order.worker.to_le_bytes());
            }
        }
        if self.is_frontier() {
            out.extend_from_slice(b"FRON");
            out.push(u8::from(self.civic_expansion));
            self.realms.write(&mut out);
        }
        if self.civic_expansion_history {
            out.extend_from_slice(b"CEXP");
            out.push(u8::from(self.civic_expansion));
        }
        if let Some(ticket) = self.civic_rendezvous {
            out.extend_from_slice(b"CRDV");
            out.extend_from_slice(&ticket.source.to_le_bytes());
            out.extend_from_slice(&ticket.worker.to_le_bytes());
            out.extend_from_slice(&ticket.last_tick.to_le_bytes());
        }
        if self.ruleset != Ruleset::V010 {
            out.extend_from_slice(b"RULE");
            out.push(self.ruleset as u8);
        }
        Ok(out)
    }
}

#[cfg(test)]
#[test]
fn civic_expansion_default_and_failed_empty_council_are_inert() {
    let mut plain = World::new(23, Preset::BoxWorld, 32).unwrap();
    let mut twin = World::new(23, Preset::BoxWorld, 32).unwrap();
    assert!(!plain.civic_expansion());
    let pristine = plain.canonical_bytes().unwrap();
    assert!(matches!(
        plain.set_civic_expansion(false),
        Err(WorldError::CivicExpansionUnchanged)
    ));
    assert_eq!(plain.canonical_bytes().unwrap(), pristine);
    for _ in 0..32 {
        plain.advance().unwrap();
        twin.advance().unwrap();
    }
    assert_eq!(
        plain.canonical_bytes().unwrap(),
        twin.canonical_bytes().unwrap()
    );
    assert!(plain.migration_status().is_none());

    twin.set_civic_expansion(true).unwrap();
    let enabled = twin.canonical_bytes().unwrap();
    assert_eq!(twin.consider_civic_expansion(32), None);
    assert_eq!(twin.canonical_bytes().unwrap(), enabled);
    twin.set_civic_expansion(false).unwrap();
    assert!(matches!(
        staged_world_checkpoint::capture_staged_world(&twin),
        Err(staged_world_checkpoint::StagedWorldError::CivicExpansionRequiresJournal)
    ));
}

fn crop_site(surface: &EntropyWorld, light: u8, (x, y): crop_plots::Tile) -> crop_plots::CropSite {
    let cell = surface
        .get_cell(i32::from(x), i32::from(y))
        .unwrap_or(EntropyCell {
            material: EntropyMaterial::Air,
            ..Default::default()
        });
    crop_plots::CropSite { cell, light }
}
fn crop_lease(civ: &civilizations::Civilizations, town: u32, (x, y): crop_plots::Tile) -> bool {
    civ.owner_at(x, y) == Some(town) && civ.towns().iter().any(|t| t.id == town && t.residents > 0)
}

fn settler_ground(
    surface: &EntropyWorld,
    side: u16,
    (x, y): settlers::Tile,
) -> settlers::SettlerTile {
    let Some(c) = surface.get_cell(i32::from(x), i32::from(y)) else {
        return settlers::SettlerTile::default();
    };
    let traversable = c.material.is_solid()
        && !c.is_pillar
        && !c.burning
        && c.lava_mu == 0
        && c.ice_mu == 0
        && c.water_mu <= 32
        && c.temp_d10 <= 470;
    let fertile = if matches!(c.material, EntropyMaterial::Soil | EntropyMaterial::Timber) {
        ((u32::from(c.vegetation_mu) + u32::from(c.soil_moisture_mu)) / 8).min(255) as u8
    } else {
        0
    };
    let mut resources = 0u8;
    for (nx, ny) in [
        (x.saturating_sub(1), y),
        (x.saturating_add(1), y),
        (x, y.saturating_sub(1)),
        (x, y.saturating_add(1)),
    ] {
        if nx >= side || ny >= side || (nx, ny) == (x, y) {
            continue;
        }
        if let Some(n) = surface.get_cell(i32::from(nx), i32::from(ny)) {
            if n.lava_mu == 0
                && !n.burning
                && (n.vegetation_mu >= 96
                    || matches!(n.material, EntropyMaterial::Stone | EntropyMaterial::Timber))
            {
                resources = resources.saturating_add(1);
            }
        }
    }
    settlers::SettlerTile {
        traversable,
        elevation_cm: c.elevation_cm,
        fertile,
        resources,
    }
}

fn settler_site(
    surface: &EntropyWorld,
    civ: &civilizations::Civilizations,
    culture: civilizations::Culture,
    (x, y): settlers::Tile,
) -> bool {
    surface
        .get_cell(i32::from(x), i32::from(y))
        .is_some_and(|c| c.temp_d10 <= culture.traits().heat_limit)
        && civ.owner_at(x, y).is_none()
        && civ
            .towns()
            .iter()
            .all(|town| u32::from(x.abs_diff(town.x)) + u32::from(y.abs_diff(town.y)) >= 6)
}

pub fn replay(
    seed: u64,
    preset: Preset,
    side: u16,
    ticks: u64,
    log: &[Input],
) -> Result<World, WorldError> {
    if ticks > 20_000
        || log.len() > 65_536
        || log.iter().any(|i| i.tick >= ticks)
        || log.windows(2).any(|pair| pair[0].tick > pair[1].tick)
    {
        return Err(WorldError::InvalidTick);
    }
    let mut world = World::new(seed, preset, side)?;
    let mut inputs = log.iter().peekable();
    for tick in 0..ticks {
        while let Some(input) = inputs.next_if(|i| i.tick == tick) {
            world.apply(*input)?;
        }
        world.advance()?;
    }
    Ok(world)
}

pub fn trial_log() -> [Input; 8] {
    use Tool::*;
    [
        Input {
            tick: 0,
            x: 12,
            y: 11,
            tool: Paint(EntropyMaterial::Timber),
        },
        Input {
            tick: 1,
            x: 15,
            y: 16,
            tool: Rain,
        },
        Input {
            tick: 1,
            x: 16,
            y: 16,
            tool: Lower,
        },
        Input {
            tick: 8,
            x: 16,
            y: 15,
            tool: Lava,
        },
        Input {
            tick: 12,
            x: 12,
            y: 11,
            tool: Ignite,
        },
        Input {
            tick: 15,
            x: 12,
            y: 11,
            tool: Quench,
        },
        Input {
            tick: 154,
            x: 14,
            y: 12,
            tool: Raise,
        },
        Input {
            tick: 900,
            x: 24,
            y: 25,
            tool: Paint(EntropyMaterial::Stone),
        },
    ]
}

/// Withdraw real live terrain stock. A safe empty cell does not manufacture
/// anything, and a capped town never cuts a tree it cannot carry away.
fn harvest_real(
    surface: &mut EntropyWorld,
    x: u16,
    y: u16,
    job: civilizations::Job,
    want: u16,
) -> u16 {
    use civilizations::Job;
    if want == 0 {
        return 0;
    }
    let (x, y) = (i32::from(x), i32::from(y));
    let Some(mut c) = surface.get_cell(x, y) else {
        return 0;
    };
    if c.burning || c.water_mu > 32 || c.lava_mu > 0 || c.ice_mu > 0 {
        return 0;
    }
    let delivered = match job {
        Job::Forage if c.material.is_flammable() => {
            let got = want.min(c.vegetation_mu / 5);
            c.vegetation_mu -= got * 5;
            got
        }
        Job::Fell if c.material == EntropyMaterial::Timber => {
            let got = want.min(c.fuel_mu / 12);
            c.fuel_mu -= got * 12;
            if got > 0 && c.fuel_mu < 12 {
                c.material = EntropyMaterial::Soil;
                c.vegetation_mu = c.vegetation_mu.min(70);
            }
            got
        }
        Job::Fell if c.material == EntropyMaterial::Soil => {
            let got = want.min(c.vegetation_mu / 18);
            c.vegetation_mu -= got * 18;
            got
        }
        Job::Quarry if matches!(c.material, EntropyMaterial::Stone | EntropyMaterial::Rubble) => {
            let got = want.min(c.durability / 20);
            c.durability -= got * 20;
            if got > 0 && c.durability < 20 {
                c.material = EntropyMaterial::Sand;
            }
            got
        }
        _ => 0,
    };
    if delivered > 0 && surface.set_cell(x, y, c).is_ok() {
        delivered
    } else {
        0
    }
}

#[cfg(test)]
mod live_harvest_tests {
    use super::*;
    use civilizations::Job;

    #[test]
    fn qualified_ethelia_lineage_charters_one_native_town_without_replacing_the_creature() {
        let mut world = World::new(501, Preset::BoxWorld, 32).unwrap();
        let (x, y) = (5, 5);
        let land = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 420,
            soil_moisture_mu: 700,
            ..Default::default()
        };
        world.surface.set_cell(x, y, land).unwrap();
        let id = world
            .spawn(bestiary::Kind::LanternMycelith, x as u16, y as u16)
            .unwrap();
        assert!(world.uplift(id, x as u16, y as u16).is_err());
        let temperature =
            (world.bestiary.get(id).unwrap().organism().thermal_optimum_c * 10.0).round() as i16;
        let habitat = EntropyCell {
            temp_d10: temperature,
            ..land
        };
        for yy in 0..32 {
            for xx in 0..32 {
                world.surface.set_cell(xx, yy, habitat).unwrap();
            }
        }
        for _ in 0..24 {
            world.advance().unwrap();
        }
        let individual = world.bestiary.get(id).unwrap();
        let (x, y) = (individual.x, individual.y);
        let lineage = individual.organism().blueprint.genome.lineage_id;
        let before = world.bestiary.encode();
        let town = world.uplift(id, x, y).unwrap();
        assert_eq!(
            world.civilizations.towns()[0].culture,
            civilizations::Culture::Mycelial
        );
        assert_eq!(world.charters.get(&lineage.0), Some(&town));
        assert_eq!(world.bestiary.encode(), before);
        let exact = world.canonical_bytes().unwrap();
        assert!(matches!(
            world.uplift(id, x, y),
            Err(WorldError::CharterRejected)
        ));
        assert_eq!(world.canonical_bytes().unwrap(), exact);
    }

    #[test]
    fn finite_live_timber_and_flood_cannot_yield_phantom_deposits() {
        let mut surface = EntropyWorld::new(
            16,
            16,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            16,
        )
        .unwrap();
        surface
            .set_cell(
                4,
                5,
                EntropyCell {
                    material: EntropyMaterial::Timber,
                    fuel_mu: 24,
                    ..Default::default()
                },
            )
            .unwrap();
        assert_eq!(harvest_real(&mut surface, 4, 5, Job::Fell, 3), 2);
        assert_eq!(harvest_real(&mut surface, 4, 5, Job::Fell, 3), 0);
        assert_eq!(
            surface.get_cell(4, 5).unwrap().material,
            EntropyMaterial::Soil
        );
        surface
            .set_cell(
                4,
                5,
                EntropyCell {
                    material: EntropyMaterial::Soil,
                    vegetation_mu: 200,
                    water_mu: 240,
                    ..Default::default()
                },
            )
            .unwrap();
        let before = surface.encode_ent1().unwrap();
        assert_eq!(harvest_real(&mut surface, 4, 5, Job::Forage, 9), 0);
        assert_eq!(surface.encode_ent1().unwrap(), before);
    }
}
