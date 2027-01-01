//! Compact procedural LUMEN HUD. Draw and hit-test consume the same clipped
//! layout. No fonts, texture uploads, or platform-specific UI dependencies.
use crate::{
    bestiary::{AfflictionEffect, Kind},
    biome_brush::Profile,
    calamities::CalamityKind,
    civilizations::{Culture, Decree, VoyagePurpose},
    crop_plots::CropReceipt,
    exotics::Recipe,
    footbridges::{BridgeAxis, BridgeSpec, Footbridge},
    gales::Spin,
    godcraft::{self, ChanceReceipt, PullReceipt},
    journal::Brush,
    powers::{self, Age, BrushShape, Direction, Intensity, Power, PowerInput},
    runic_patterns::{Rule, Stamp},
    skyfronts::{self, FrontKind, FrontSpec},
    specimen_studio::CatalogEntry,
    tide_call::{TideReceipt, TideSpec, MAX_HALF_WIDTH, MAX_REACH},
    trait_book::TraitSlot,
    GaleReceipt, Input, Tool, World, WorldError,
};
use eidolith::{
    boss_engine::BossActionState,
    entropy::{EntropyCell, EntropyMaterial},
    lumen_aion::LumenQuadInstance,
};
use eidolith_ethelia::{
    blueprint::DevelopmentalStage,
    taxonomy::{BodyPlan, KingdomId},
};
use eidolith_prometheus::png::ImageRgba;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldChoice {
    VerdantHexapod,
    RootedBotanical,
    CrystallineOctopod,
    OceanicPelagic,
    VerdantCervid,
    FungalMyceloid,
    VolcanicCarapace,
    FungalHexapod,
    CrystalCarapace,
    VolcanicSerpent,
    GladeMite,
    UmbralWalker,
    UmbralJelly,
    CanopyShellback,
    WalkingGrove,
}

impl FieldChoice {
    pub const ALL: [Self; 15] = [
        Self::VerdantHexapod,
        Self::RootedBotanical,
        Self::CrystallineOctopod,
        Self::OceanicPelagic,
        Self::VerdantCervid,
        Self::FungalMyceloid,
        Self::VolcanicCarapace,
        Self::FungalHexapod,
        Self::CrystalCarapace,
        Self::VolcanicSerpent,
        Self::GladeMite,
        Self::UmbralWalker,
        Self::UmbralJelly,
        Self::CanopyShellback,
        Self::WalkingGrove,
    ];
    pub const fn entry(self) -> CatalogEntry {
        let (kingdom, plan) = match self {
            Self::VerdantHexapod => (KingdomId::VerdantWoodlands, BodyPlan::HexapodArthropod),
            Self::RootedBotanical | Self::WalkingGrove => {
                (KingdomId::VerdantWoodlands, BodyPlan::BotanicalAmbulatory)
            }
            Self::CrystallineOctopod => (KingdomId::CrystallineCaverns, BodyPlan::OctopodArachnid),
            Self::OceanicPelagic => (KingdomId::OceanicAbyssal, BodyPlan::AquaticPelagic),
            Self::VerdantCervid => (KingdomId::VerdantWoodlands, BodyPlan::CervidQuadruped),
            Self::FungalMyceloid => (KingdomId::BioluminescentFungal, BodyPlan::MyceloidBiped),
            Self::VolcanicCarapace => (KingdomId::VolcanicExtreme, BodyPlan::ArmoredCarapace),
            Self::FungalHexapod => (KingdomId::BioluminescentFungal, BodyPlan::HexapodArthropod),
            Self::CrystalCarapace => (KingdomId::CrystallineCaverns, BodyPlan::ArmoredCarapace),
            Self::VolcanicSerpent => (KingdomId::VolcanicExtreme, BodyPlan::SerpentineSegmented),
            Self::GladeMite => (KingdomId::MicrofaunaTinyLife, BodyPlan::HexapodArthropod),
            Self::UmbralWalker => (KingdomId::CorruptedAfflicted, BodyPlan::MyceloidBiped),
            Self::UmbralJelly => (KingdomId::XenomorphicUnknown, BodyPlan::GelatinousAmoeboid),
            Self::CanopyShellback => (KingdomId::VerdantWoodlands, BodyPlan::ArmoredCarapace),
        };
        CatalogEntry { kingdom, plan }
    }
    pub const fn stage(self) -> DevelopmentalStage {
        match self {
            Self::RootedBotanical => DevelopmentalStage::Dormant,
            _ => DevelopmentalStage::MatureAdult,
        }
    }
    pub fn design(self, world_seed: u64, tick: u64, x: u16, y: u16) -> u32 {
        let family = match self {
            Self::VerdantHexapod => 1u64,
            Self::RootedBotanical => 2,
            Self::CrystallineOctopod => 3,
            Self::OceanicPelagic => 4,
            Self::VerdantCervid => 5,
            Self::FungalMyceloid => 6,
            Self::VolcanicCarapace => 7,
            Self::FungalHexapod => 8,
            Self::CrystalCarapace => 9,
            Self::VolcanicSerpent => 10,
            Self::GladeMite => 11,
            Self::UmbralWalker => 12,
            Self::UmbralJelly => 13,
            Self::CanopyShellback => 14,
            Self::WalkingGrove => 15,
        };
        let mut n = world_seed
            ^ tick.rotate_left(27)
            ^ (family << 48)
            ^ (u64::from(x) << 16)
            ^ u64::from(y);
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        n = (n ^ (n >> 27)).wrapping_mul(0x94d049bb133111eb);
        (n ^ (n >> 31)) as u32
    }
    const fn label(self) -> &'static str {
        match self {
            Self::VerdantHexapod => "Field hex",
            Self::RootedBotanical => "Rooted sprout",
            Self::CrystallineOctopod => "Crystal octo",
            Self::OceanicPelagic => "Pelagic",
            Self::VerdantCervid => "Field cervid",
            Self::FungalMyceloid => "Field myceloid",
            Self::VolcanicCarapace => "Cinder shellback",
            Self::FungalHexapod => "Glow hexapod",
            Self::CrystalCarapace => "Crystal shellback",
            Self::VolcanicSerpent => "Ember serpent",
            Self::GladeMite => "Glade mite",
            Self::UmbralWalker => "Umbral walker",
            Self::UmbralJelly => "Umbral jelly",
            Self::CanopyShellback => "Canopy shellback",
            Self::WalkingGrove => "Walking grove",
        }
    }
    const fn hint(self) -> &'static str {
        match self {
            Self::VerdantHexapod
            | Self::RootedBotanical
            | Self::VerdantCervid
            | Self::CanopyShellback
            | Self::WalkingGrove => "Tap temperate canopy",
            Self::CrystallineOctopod | Self::CrystalCarapace => "Tap mineral shelf",
            Self::OceanicPelagic => "Tap open water",
            Self::FungalMyceloid | Self::FungalHexapod => "Tap damp forest floor",
            Self::VolcanicCarapace | Self::VolcanicSerpent => "Tap cooled volcanic ground",
            Self::GladeMite => "Tap damp soil or paint Whisper Glade",
            Self::UmbralWalker | Self::UmbralJelly => "Tap ground painted with Umbral Shelf",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    Land,
    Weather,
    Life,
    Towns,
    Ages,
    Inspect,
}

impl Category {
    pub const ALL: [Self; 6] = [
        Self::Land,
        Self::Weather,
        Self::Life,
        Self::Towns,
        Self::Ages,
        Self::Inspect,
    ];
    fn label(self) -> &'static str {
        match self {
            Self::Land => "Land",
            Self::Weather => "Weather",
            Self::Life => "Life",
            Self::Towns => "Towns",
            Self::Ages => "Ages",
            Self::Inspect => "Inspect",
        }
    }
    /// Parchment-gold, rain glass, leaf jade, harbor brass, dusk violet,
    /// and pale survey teal. All retain the same dark slate foundation.
    fn theme(self) -> ([f32; 3], [u8; 5]) {
        match self {
            Self::Land => (
                [0.91, 0.72, 0.42],
                [0b00100, 0b01110, 0b10101, 0b11111, 0b11111],
            ),
            Self::Weather => (
                [0.51, 0.79, 0.97],
                [0b00110, 0b01100, 0b11110, 0b00110, 0b01100],
            ),
            Self::Life => (
                [0.59, 0.89, 0.62],
                [0b00111, 0b01101, 0b11111, 0b01110, 0b10000],
            ),
            Self::Towns => (
                [0.97, 0.69, 0.56],
                [0b10101, 0b11111, 0b01110, 0b01010, 0b11111],
            ),
            Self::Ages => (
                [0.81, 0.72, 0.99],
                [0b00100, 0b01110, 0b11011, 0b01110, 0b00100],
            ),
            Self::Inspect => (
                [0.62, 0.90, 0.87],
                [0b01100, 0b10010, 0b10010, 0b01101, 0b00011],
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Power(Power),
    StarfallScatter,
    Paint(EntropyMaterial),
    Biome(Profile),
    Gale(Spin),
    Spawn(Kind),
    Breed,
    SpawnExotic(Recipe),
    DeployField(FieldChoice),
    AwakenGrove,
    Rune(Rule, Stamp),
    ClearRune,
    ShepherdPull,
    GuideWildlife,
    RuneOfChance,
    Aethermire,
    TideCall,
    Siltweave,
    Skyfront(FrontKind),
    Tornado(Spin),
    Found(Culture),
    SendSettlers(Culture),
    Fortify,
    Wardglint,
    PlantCrop,
    HarvestCrop,
    AssignFarmhand,
    ClearFarmhand,
    MigrateWorker,
    RecallMigrant,
    Naval(VoyagePurpose),
    Caravan,
    BuildFootbridge(BridgeAxis),
    BridgeCaravan,
    Uplift,
    RecallCaravan,
    Diplomacy(Decree),
    Summon(CalamityKind),
    Ward,
    Drive,
    ReleaseControl,
    MagmaVent,
    CalamityBurst,
    Afflict(AfflictionEffect),
    EditTrait(TraitSlot),
    Inspect,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudCommand {
    ToggleAgeCycle,
    SetAge(Age),
    Step,
    TogglePause,
    ConfirmWardglint,
    CancelWardglint,
    NextMigrant,
    SelectMigrant,
    ConfirmMigrant,
    CancelMigrant,
    ToggleCivicExpansion,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudHit {
    Outside,
    Consumed,
    Command(HudCommand),
}
/// Host intents, not physics mutations. The host retains the selected boss
/// and records successful movement/release through its journal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlRequest {
    DriveTile { x: u16, y: u16 },
    Release { id: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavalTap {
    Inactive,
    MissingTown,
    Origin(u32),
    Destination {
        purpose: VoyagePurpose,
        origin: u32,
        destination: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaravanTap {
    Inactive,
    MissingTown,
    Origin(u32),
    Destination { origin: u32, destination: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BridgeCaravanTap {
    Inactive,
    MissingBridge,
    Bridge(u32),
    MissingTown,
    Origin(u32),
    Destination {
        origin: u32,
        destination: u32,
        bridge: u32,
    },
}

pub fn footbridge_target(world: &World, x: u16, y: u16) -> Option<Footbridge> {
    world
        .footbridges()?
        .bridges()
        .iter()
        .copied()
        .filter(|b| b.spec.wet == (x, y) && world.bridge_live(*b))
        .min_by_key(|b| b.id)
}

pub fn caravan_target(world: &World, x: u16, y: u16) -> Option<u32> {
    world
        .civilizations()
        .caravans()
        .iter()
        .filter(|route| {
            route.position == (x, y)
                && route.cargo == crate::civilizations::Cargo::Timber
                && !route.returning
        })
        .map(|route| route.id)
        .min()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiplomacyTap {
    Inactive,
    MissingTown,
    Origin(u32),
    Destination { decree: Decree, a: u32, b: u32 },
}

#[derive(Clone, Copy)]
enum TownPairTap {
    MissingTown,
    Origin(u32),
    Pair(u32, u32),
}

/// A live town center takes precedence over an overlapping native claim.
pub fn town_target(world: &World, x: u16, y: u16) -> Option<u32> {
    world.cell(x, y)?;
    world
        .civilizations()
        .towns()
        .iter()
        .find(|t| (t.x, t.y) == (x, y) && t.residents > 0)
        .map(|t| t.id)
        .or_else(|| crop_town_target(world, x, y))
}

/// Crop leases use the authoritative owner of the exact tapped tile.
pub fn crop_town_target(world: &World, x: u16, y: u16) -> Option<u32> {
    world.cell(x, y)?;
    let civ = world.civilizations();
    let owner = civ.owner_at(x, y)?;
    civ.towns()
        .iter()
        .any(|t| t.id == owner && t.residents > 0)
        .then_some(owner)
}

/// Find an actual current crop plot; do not guess maturity or substitute a
/// nearby plot. The native harvest path owns the remaining checks.
pub fn crop_target(world: &World, x: u16, y: u16) -> Option<u64> {
    world.cell(x, y)?;
    world
        .crops()?
        .plots()
        .iter()
        .find(|p| p.tile() == (x, y))
        .map(|p| p.id())
}

/// A farm order must name one current plot and its real authoritative owner.
pub(crate) fn farmhand_plot_pick(world: &World, x: u16, y: u16) -> Option<(u32, u64)> {
    let owner = crop_town_target(world, x, y)?;
    let mut at = world
        .crops()?
        .plots()
        .iter()
        .filter(|plot| plot.tile() == (x, y));
    match (at.next(), at.next()) {
        (Some(plot), None) if plot.town() == owner => Some((owner, plot.id())),
        _ => None,
    }
}

/// Clearing an order only applies to a live town's exact center, never its
/// overlapping territorial claim or the closest town.
pub(crate) fn farmhand_town_pick(world: &World, x: u16, y: u16) -> Option<u32> {
    let mut at = world
        .civilizations()
        .towns()
        .iter()
        .filter(|town| (town.x, town.y) == (x, y) && town.residents > 0);
    match (at.next(), at.next()) {
        (Some(town), None) if world.farmhand(town.id).is_some() => Some(town.id),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FarmhandStatus {
    order: crate::FarmhandOrder,
    at_plot: bool,
}

/// Actual settlement center first, then native authoritative owner. Clear
/// vanished origins, and never turn a repeated first tap into a command.
fn pick_town_pair(staged: &mut Option<u32>, world: &World, x: u16, y: u16) -> TownPairTap {
    let civ = world.civilizations();
    let live = |id: u32| civ.towns().iter().any(|t| t.id == id && t.residents > 0);
    if staged.is_some_and(|id| !live(id)) {
        *staged = None;
    }
    let Some(id) = town_target(world, x, y) else {
        return TownPairTap::MissingTown;
    };
    match *staged {
        Some(a) if a != id => TownPairTap::Pair(a, id),
        _ => {
            *staged = Some(id);
            TownPairTap::Origin(id)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionResult {
    StarfallScattered(crate::StarfallScatterReceipt),
    Changed(powers::PowerReceipt),
    Creature(u64),
    ExoticCreature(u32),
    FieldDeployed(u64),
    BiomePainted(bool),
    Gale(GaleReceipt),
    RunesSeeded(u16),
    RunesCleared(bool),
    Pulled(PullReceipt),
    Chance(ChanceReceipt),
    Aethermire(u16),
    Tide(TideReceipt),
    Skyfront(u32),
    Tornado(u32),
    Settlement(u32),
    Chartered(u32),
    Settlers(u64),
    Fortified(u32),
    CropPlanted(u64),
    CropHarvested(CropReceipt),
    NavalOrigin(u32),
    NavalLaunched(VoyagePurpose),
    CaravanOrigin(u32),
    FootbridgeBuilt(u32),
    BridgeSelected(u32),
    BridgeCaravanOrigin(u32),
    BridgeCaravanLaunched(u32),
    CaravanLaunched(u32),
    CaravanRecalled(u32),
    DiplomacyOrigin(u32),
    Decreed(Decree),
    Summoned(u32),
    Warded(u16),
    Afflicted(u64),
    TraitEdited {
        id: u64,
        slot: TraitSlot,
        value_permille: u16,
    },
    Control(ControlRequest),
    Rejected,
    Inspection {
        cell: EntropyCell,
        creature: Option<u64>,
        town: Option<u32>,
    },
}

/// Resolve a live creature on the tapped authoritative tile. Stable ID
/// order resolves coincident individuals; never substitutes a nearby tile.
pub fn creature_target(world: &World, x: u16, y: u16) -> Option<u64> {
    world.cell(x, y)?;
    world
        .bestiary()
        .individuals()
        .filter(|e| e.health > 0 && (e.x, e.y) == (x, y))
        .map(|e| e.id)
        .min()
}

/// Pick an eligible founder on the exact tapped tile, not the oldest
/// unrelated actor occupying it. World remains authoritative for charter rules.
pub fn uplift_target(world: &World, x: u16, y: u16) -> Option<u64> {
    let cell = world.cell(x, y)?;
    let bestiary = world.bestiary();
    bestiary
        .individuals()
        .filter(|e| (e.x, e.y) == (x, y))
        .filter(|e| bestiary.can_uplift(e.id, x, y, cell).is_ok())
        .map(|e| e.id)
        .min()
}

/// Select a real boss with an unbroken part under this world tile. Mirrors
/// Calamities::strike's hit envelope; strike remains authoritative for
/// cooldown, part acceptance, and damage.
pub fn ward_target(world: &World, x: u16, y: u16) -> Option<u32> {
    boss_target(world, x, y, None)
}

/// Live Flintskitter (and Cindercoil under v0.2.0) can be driven and aimed lawfully.
pub fn drive_target(world: &World, x: u16, y: u16) -> Option<u32> {
    let filter = if world.ruleset() == crate::Ruleset::V020 {
        None
    } else {
        Some(CalamityKind::Flintskitter)
    };
    boss_target(world, x, y, filter)
}

fn boss_target(world: &World, x: u16, y: u16, kind: Option<CalamityKind>) -> Option<u32> {
    world.cell(x, y)?;
    let (px, py) = (f32::from(x) + 0.5, f32::from(y) + 0.5);
    world
        .calamities()
        .encounters()
        .iter()
        .filter(|e| {
            e.boss.action_state != BossActionState::Defeated && kind.map_or(true, |k| e.kind == k)
        })
        .flat_map(|e| {
            e.boss.parts.iter().filter_map(move |p| {
                let (dx, dy) = (p.world_x - px, p.world_y - py);
                (!p.broken && dx.abs() <= p.half_w + 0.5 && dy.abs() <= p.half_h + 0.5).then_some((
                    dx * dx + dy * dy,
                    e.boss.id,
                    p.id,
                ))
            })
        })
        .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)))
        .map(|(_, id, _)| id)
}

/// Registered finite rune aperture. Near a realm edge, shift the entire
/// patch inward while keeping the clicked tile inside it.
pub fn rune_window(side: u16, x: u16, y: u16) -> Option<([u16; 2], [u8; 2])> {
    if side == 0 || x >= side || y >= side {
        return None;
    }
    let width = side.min(8);
    let origin = [x, y].map(|p| p.saturating_sub(width / 2).min(side - width));
    Some((origin, [width as u8; 2]))
}

pub fn run_command(world: &mut World, command: HudCommand) -> Result<bool, WorldError> {
    match command {
        HudCommand::SetAge(age) => world.set_age(world.tick(), age),
        HudCommand::Step => {
            world.advance()?;
            Ok(true)
        }
        // Continuous scheduling belongs to the input/render host.
        HudCommand::TogglePause
        | HudCommand::ToggleAgeCycle
        | HudCommand::ConfirmWardglint
        | HudCommand::CancelWardglint
        | HudCommand::NextMigrant
        | HudCommand::SelectMigrant
        | HudCommand::ConfirmMigrant
        | HudCommand::CancelMigrant
        | HudCommand::ToggleCivicExpansion => Ok(false),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum WardglintStage {
    Emitter {
        unit: crate::wardglint::Unit,
        tick: u64,
    },
    Ready {
        emitter: crate::wardglint::Unit,
        target: crate::wardglint::Unit,
        tick: u64,
        plan: crate::wardglint::Plan,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MigrantPick {
    source: u32,
    worker: u32,
    origin: (u16, u16),
    tick: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MigrantStage {
    Candidate(MigrantPick),
    Worker(MigrantPick),
    Ready {
        pick: MigrantPick,
        target: (u16, u16),
    },
    Recall {
        lease: u32,
        worker: u32,
        tile: (u16, u16),
        tick: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct MigrantDisplay {
    lease: u32,
    worker: u32,
    phase: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hud {
    category: Category,
    selected: Action,
    page: usize,
    open: bool,
    direction: Direction,
    brush: Option<Brush>,
    naval_origin: Option<u32>,
    bridge_caravan_bridge: Option<Footbridge>,
    bridge_caravan_origin: Option<u32>,
    diplomacy_origin: Option<u32>,
    paused: bool,
    scene_page_ready: bool,
    awakening_enabled: bool,
    goblin_charters: bool,
    age_cycle_enabled: bool,
    civic_expansion_enabled: bool,
    trait_value_permille: u16,
    wardglint: Option<WardglintStage>,
    wardglint_notice: Option<&'static str>,
    farmhand_town: Option<u32>,
    farmhand_status: Option<FarmhandStatus>,
    farmhand_notice: Option<&'static str>,
    silt_status: Option<Result<crate::siltweave::SiltweaveReceipt, ()>>,
    migrant: Option<MigrantStage>,
    migrant_notice: Option<&'static str>,
    migrant_display: Option<MigrantDisplay>,
    breeding_parents: [Option<u64>; 2],
    breeding_notice: Option<&'static str>,
    accessibility_scale_tenths: Option<u8>,
}
impl Default for Hud {
    fn default() -> Self {
        Self {
            category: Category::Land,
            selected: Action::Inspect,
            page: 0,
            open: true,
            direction: Direction::East,
            brush: None,
            naval_origin: None,
            bridge_caravan_bridge: None,
            bridge_caravan_origin: None,
            diplomacy_origin: None,
            paused: true,
            scene_page_ready: false,
            awakening_enabled: false,
            goblin_charters: false,
            age_cycle_enabled: false,
            civic_expansion_enabled: false,
            trait_value_permille: 500,
            wardglint: None,
            wardglint_notice: None,
            farmhand_town: None,
            farmhand_status: None,
            farmhand_notice: None,
            silt_status: None,
            migrant: None,
            migrant_notice: None,
            migrant_display: None,
            breeding_parents: [None; 2],
            breeding_notice: None,
            accessibility_scale_tenths: None,
        }
    }
}

#[derive(Clone, Copy)]
enum Target {
    Category(Category),
    Select(Action),
    Command(HudCommand),
    Direction,
    Shape,
    Radius,
    Intensity,
    TraitValue,
    Prev,
    Next,
    Status,
}
#[derive(Clone, Copy)]
struct Rect {
    x: u16,
    y: u16,
    w: u16,
    h: u16,
}
impl Rect {
    fn contains(self, x: f32, y: f32) -> bool {
        (f32::from(self.x)..f32::from(self.x + self.w)).contains(&x)
            && (f32::from(self.y)..f32::from(self.y + self.h)).contains(&y)
    }
}

struct Button {
    rect: Rect,
    text: String,
    target: Target,
}
struct Layout {
    backing: Rect,
    heading: Option<Rect>,
    buttons: Vec<Button>,
}
const MIN_LOGICAL: [u16; 2] = [144, 116];

#[derive(Clone, Copy)]
struct HudTransform {
    logical: [u16; 2],
    offset: [u16; 2],
    scale: f32,
}
impl HudTransform {
    fn new(pane: [u16; 2], override_tenths: Option<u8>) -> Option<Self> {
        if pane[0] < MIN_LOGICAL[0] || pane[1] < MIN_LOGICAL[1] {
            return None;
        }
        let auto = f32::from(pane[0].min(pane[1])) / 700.0;
        let desired = override_tenths
            .map_or(auto, |q| f32::from(q) / 10.0)
            .clamp(1.0, 2.8);
        let fit = (f32::from(pane[0]) / f32::from(MIN_LOGICAL[0]))
            .min(f32::from(pane[1]) / f32::from(MIN_LOGICAL[1]));
        let scale = desired.min(fit);
        let logical = std::array::from_fn(|axis| {
            ((f32::from(pane[axis]) / scale).floor() as u16).max(MIN_LOGICAL[axis])
        });
        let slack: [u16; 2] = std::array::from_fn(|axis| {
            pane[axis].saturating_sub((f32::from(logical[axis]) * scale).round() as u16)
        });
        // Keep the menu centered and pinned to the same bottom edge, even
        // when physical extent divided by scale leaves a spare pixel.
        Some(Self {
            logical,
            offset: [slack[0] / 2, slack[1]],
            scale,
        })
    }

    fn edge(self, axis: usize, logical: f32) -> f32 {
        (logical * self.scale).round() + f32::from(self.offset[axis])
    }

    fn rect(self, r: Rect) -> Rect {
        let (x, y) = (
            self.edge(0, r.x.into()) as u16,
            self.edge(1, r.y.into()) as u16,
        );
        let (right, bottom) = (
            self.edge(0, (r.x + r.w).into()) as u16,
            self.edge(1, (r.y + r.h).into()) as u16,
        );
        Rect {
            x,
            y,
            w: right - x,
            h: bottom - y,
        }
    }

    fn quad(self, q: &mut LumenQuadInstance) {
        q.x0 = self.edge(0, q.x0);
        q.x1 = self.edge(0, q.x1);
        q.y0 = self.edge(1, q.y0);
        q.y1 = self.edge(1, q.y1);
    }
}

type Entry = (Target, &'static str);

fn entries(category: Category, paused: bool, scene_page_ready: bool) -> Vec<Entry> {
    use Action::{
        Afflict, Drive, Found, Inspect, Paint, Power as PowerAction, ReleaseControl, Spawn, Summon,
        Ward,
    };
    use Target::Select;
    let power = |p, key| (Select(PowerAction(p)), key);
    match category {
        Category::Land => vec![
            power(Power::RaiseBench, "Raise"),
            power(Power::LowerBasin, "Lower"),
            (Target::Shape, "Shape"),
            (Target::Radius, "Size"),
            (Target::Intensity, "Force"),
            power(Power::Faultwake, "Faultwake"),
            power(Power::Starfall, "Starfall"),
            power(Power::StoneShelter, "Shelter"),
            power(Power::Mendstone, "Mendstone"),
            (Select(Paint(EntropyMaterial::Soil)), "Soil"),
            (Select(Paint(EntropyMaterial::Sand)), "Sand"),
            (Select(Paint(EntropyMaterial::Stone)), "Stone"),
            (Select(Paint(EntropyMaterial::Timber)), "Timber"),
            (
                Select(Action::Rune(Rule::Life, Stamp::Blinker)),
                "Rune Life",
            ),
            (
                Select(Action::Rune(Rule::Parity, Stamp::Cross)),
                "Rune parity",
            ),
            (Select(Action::ClearRune), "Clear rune"),
            (Select(Action::RuneOfChance), "Chance rune"),
        ]
        .into_iter()
        .chain(
            Profile::ALL
                .into_iter()
                .map(|p| (Select(Action::Biome(p)), p.label())),
        )
        .chain([(Select(Action::StarfallScatter), "Starfall scatter")])
        .collect(),
        Category::Weather => vec![
            power(Power::RainHalo, "Rain"),
            power(Power::QuenchHalo, "Quench"),
            power(Power::GuidingStream, "Stream"),
            (Target::Direction, "Direction"),
            (Target::Shape, "Shape"),
            (Target::Radius, "Size"),
            (Target::Intensity, "Force"),
            power(Power::StormArc, "Storm arc"),
            power(Power::RimeVeil, "Rime"),
            power(Power::Dryspell, "Dryspell"),
            power(Power::Thawtouch, "Thaw"),
            (Select(Action::Aethermire), "Aethermire"),
            (Select(Action::TideCall), "Tide call"),
            (Select(Action::Gale(Spin::Clockwise)), "Gale CW"),
            (Select(Action::Gale(Spin::CounterClockwise)), "Gale CCW"),
            (Select(Action::Skyfront(FrontKind::Rain)), "Rain front"),
            (Select(Action::Skyfront(FrontKind::Snow)), "Snow front"),
            (Select(Action::Tornado(Spin::Clockwise)), "Tornado CW"),
            (
                Select(Action::Tornado(Spin::CounterClockwise)),
                "Tornado CCW",
            ),
            (Select(Action::Siltweave), "Siltweave"),
            (Select(Action::MagmaVent), "Magma vent"),
        ],
        Category::Life => vec![
            power(Power::SeedBlessing, "Seed bless"),
            (Target::Shape, "Shape"),
            (Target::Radius, "Size"),
            (Target::Intensity, "Force"),
            (Select(Spawn(Kind::VerdantStag)), "Stag"),
            (Select(Spawn(Kind::LanternMycelith)), "Mycelith"),
            (Select(Spawn(Kind::AbyssShoal)), "Abyss shoal"),
            (Select(Spawn(Kind::CrystalGrazer)), "Grazer"),
            (Select(Spawn(Kind::AetherDrift)), "Aether drift"),
            (Select(Spawn(Kind::GloomStalker)), "Stalker"),
            (Select(Afflict(AfflictionEffect::PrismBind)), "Prism bind"),
            (
                Select(Afflict(AfflictionEffect::LanternSurge)),
                "Lantern surge",
            ),
            (Select(Afflict(AfflictionEffect::Clear)), "Clear effect"),
            (Select(Afflict(AfflictionEffect::Wardlight)), "Wardlight"),
            (Select(Afflict(AfflictionEffect::Dreamhold)), "Dreamhold"),
            (
                Select(Action::SpawnExotic(Recipe::CanopySkimmer)),
                "Skimmer",
            ),
            (Select(Action::SpawnExotic(Recipe::MireJelly)), "Mire jelly"),
            (
                Select(Action::SpawnExotic(Recipe::QuartzSerpent)),
                "Quartz snake",
            ),
            (
                Select(Action::SpawnExotic(Recipe::AbyssLantern)),
                "Abyss lamp",
            ),
            (
                Select(Action::SpawnExotic(Recipe::CinderShell)),
                "Cinder shell",
            ),
            (Select(Action::SpawnExotic(Recipe::Suncrest)), "Suncrest"),
            (Select(Action::ShepherdPull), "Shepherd"),
        ]
        .into_iter()
        .chain(
            FieldChoice::ALL
                .into_iter()
                .filter(move |choice| {
                    scene_page_ready
                        && !matches!(
                            choice,
                            FieldChoice::CanopyShellback | FieldChoice::WalkingGrove
                        )
                })
                .map(|choice| (Select(Action::DeployField(choice)), choice.label())),
        )
        .chain([(Select(Action::Breed), "Pair wildlife")])
        // Keep the existing Pair and field tools on their legacy pages.
        .chain(
            [FieldChoice::CanopyShellback, FieldChoice::WalkingGrove]
                .into_iter()
                .filter(move |_| scene_page_ready)
                .map(|choice| (Select(Action::DeployField(choice)), choice.label())),
        )
        .chain([(Select(Action::GuideWildlife), "Guide wildlife")])
        .collect(),
        Category::Towns => Culture::ALL
            .into_iter()
            .map(|c| (Select(Found(c)), c.name()))
            .chain([
                (Select(Action::Naval(VoyagePurpose::Migration)), "Migration"),
                (Select(Action::Naval(VoyagePurpose::Raid)), "Raid"),
                (Select(Action::Naval(VoyagePurpose::Supply)), "Supply"),
                (Select(Action::Caravan), "Land caravan"),
                (Select(Action::RecallCaravan), "Recall caravan"),
                (Select(Action::Diplomacy(Decree::Truce)), "Truce"),
                (Select(Action::Diplomacy(Decree::Alliance)), "Alliance"),
                (Select(Action::Diplomacy(Decree::Dissolve)), "Dissolve pact"),
            ])
            .chain(
                Culture::ALL
                    .into_iter()
                    .map(|c| (Select(Action::SendSettlers(c)), settler_label(c))),
            )
            .chain([
                (Select(Action::Fortify), "Fortify"),
                (Select(Action::PlantCrop), "Plant crop"),
                (Select(Action::HarvestCrop), "Harvest crop"),
                (Select(Action::Uplift), "Found Lantern Kin"),
                (
                    Select(Action::BuildFootbridge(BridgeAxis::EastWest)),
                    "Bridge E-W",
                ),
                (
                    Select(Action::BuildFootbridge(BridgeAxis::NorthSouth)),
                    "Bridge N-S",
                ),
                (Select(Action::BridgeCaravan), "Bridge caravan"),
                (Select(Action::AssignFarmhand), "Assign farmhand"),
                (Select(Action::ClearFarmhand), "Clear farmhand"),
                (Select(Action::MigrateWorker), "Migrate worker"),
                (Select(Action::RecallMigrant), "Recall migrant"),
                (
                    Target::Command(HudCommand::ToggleCivicExpansion),
                    "Civic expansion",
                ),
                (Select(Action::Naval(VoyagePurpose::Siege)), "Naval siege"),
            ])
            .collect(),
        Category::Ages => Age::ALL
            .into_iter()
            .map(|a| (Target::Command(HudCommand::SetAge(a)), a.name()))
            .chain([
                (Select(Summon(CalamityKind::Cindercoil)), "Cindercoil"),
                (Select(Summon(CalamityKind::Flintskitter)), "Flintskitter"),
                (Target::Command(HudCommand::ToggleAgeCycle), "Auto ages"),
            ])
            .collect(),
        Category::Inspect => vec![
            (Select(Inspect), "Tile survey"),
            (Select(Ward), "Boss ward"),
            (Select(Drive), "Drive boss"),
            (Select(ReleaseControl), "Release boss"),
            (Target::Command(HudCommand::Step), "Step tick"),
            (
                Target::Command(HudCommand::TogglePause),
                if paused { "Play" } else { "Pause" },
            ),
            (Target::TraitValue, "Trait value"),
        ]
        .into_iter()
        .chain(
            TraitSlot::ALL
                .into_iter()
                .map(|slot| (Select(Action::EditTrait(slot)), trait_label(slot))),
        )
        .chain([
            (Select(Action::Wardglint), "Wardglint"),
            (
                Target::Command(HudCommand::ConfirmWardglint),
                "Confirm ward",
            ),
            (Target::Command(HudCommand::CancelWardglint), "Cancel ward"),
            (Select(Action::CalamityBurst), "Calamity burst"),
        ])
        .collect(),
    }
}

fn trait_label(slot: TraitSlot) -> &'static str {
    match slot {
        TraitSlot::Stature => "Stature",
        TraitSlot::LanternGlow => "Lantern glow",
        TraitSlot::PrismSheen => "Prism sheen",
        TraitSlot::StrideReach => "Stride reach",
        TraitSlot::Caution => "Caution",
        TraitSlot::SocialAffinity => "Social",
        TraitSlot::ThermalComfort => "Warmth",
        TraitSlot::Curiosity => "Curiosity",
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolInfo {
    pub name: &'static str,
    pub category: Category,
    pub effect: &'static str,
    pub brushable: bool,
}

/// Truthful original metadata for every powers-drawer action.
pub fn tool_info(action: Action) -> ToolInfo {
    match action {
        Action::Power(p) => {
            let info = powers::CATALOG.iter().find(|i| i.power == p);
            let category = match p {
                Power::RainHalo
                | Power::QuenchHalo
                | Power::GuidingStream
                | Power::StormArc
                | Power::RimeVeil
                | Power::Dryspell
                | Power::Thawtouch => Category::Weather,
                Power::SeedBlessing => Category::Life,
                _ => Category::Land,
            };
            ToolInfo {
                name: info.map_or("Power", |i| i.name),
                category,
                effect: info.map_or("Applies an authoritative ENTROPY power.", |i| i.effect),
                brushable: p != Power::GuidingStream && p != Power::StoneShelter,
            }
        }
        Action::StarfallScatter => ToolInfo {
            name: "Starfall Scatter",
            category: Category::Land,
            effect: "Carves a crater bowl and scatters nearby live wildlife outward.",
            brushable: true,
        },
        Action::Paint(mat) => ToolInfo {
            name: match mat {
                EntropyMaterial::Soil => "Soil",
                EntropyMaterial::Sand => "Sand",
                EntropyMaterial::Stone => "Stone",
                EntropyMaterial::Timber => "Timber",
                _ => "Terrain",
            },
            category: Category::Land,
            effect: "Paints authoritative ENTROPY material mirrored to ATLAS.",
            brushable: true,
        },
        Action::Biome(p) => ToolInfo {
            name: p.label(),
            category: Category::Land,
            effect: "Paints a regional biome profile with moisture and material cues.",
            brushable: true,
        },
        Action::Rune(..) => ToolInfo {
            name: "Rune Stamp",
            category: Category::Land,
            effect: "Seeds a bounded cellular rune field on the selected patch.",
            brushable: false,
        },
        Action::ClearRune => ToolInfo {
            name: "Clear Rune",
            category: Category::Land,
            effect: "Clears active cellular rune overlays.",
            brushable: false,
        },
        Action::RuneOfChance => ToolInfo {
            name: "Chance Rune",
            category: Category::Land,
            effect: "Triggers a deterministic tile blessing or weather roll.",
            brushable: false,
        },
        Action::Aethermire => ToolInfo {
            name: "Aethermire",
            category: Category::Weather,
            effect: "Spreads bounded reactive arcane mire that water quiets.",
            brushable: false,
        },
        Action::TideCall => ToolInfo {
            name: "Tide Call",
            category: Category::Weather,
            effect: "Drives a directional wave pulse across water and shore.",
            brushable: true,
        },
        Action::Gale(_) => ToolInfo {
            name: "Gale",
            category: Category::Weather,
            effect: "Applies a spinning gust that moves nearby creatures lawfully.",
            brushable: true,
        },
        Action::Skyfront(kind) => ToolInfo {
            name: match kind {
                FrontKind::Rain => "Rain Front",
                FrontKind::Snow => "Snow Front",
            },
            category: Category::Weather,
            effect: "Launches a moving weather front across the realm.",
            brushable: true,
        },
        Action::Tornado(_) => ToolInfo {
            name: "Tornado",
            category: Category::Weather,
            effect: "Summons a wandering vortex that reacts with ground and actors.",
            brushable: true,
        },
        Action::Siltweave => ToolInfo {
            name: "Siltweave",
            category: Category::Weather,
            effect: "Settles suspended water silt into exposed riverbank deposits.",
            brushable: true,
        },
        Action::MagmaVent => ToolInfo {
            name: "Magma Vent",
            category: Category::Weather,
            effect: "Pours bounded molten lava that flows downhill, ignites fuel, and quenches with water into stone.",
            brushable: true,
        },
        Action::Spawn(_) => ToolInfo {
            name: "Spawn Creature",
            category: Category::Life,
            effect: "Places a live ETHELIA organism on compatible terrain.",
            brushable: false,
        },
        Action::Breed => ToolInfo {
            name: "Pair Wildlife",
            category: Category::Life,
            effect: "Select two mature adults, then tap ground to breed offspring.",
            brushable: false,
        },
        Action::SpawnExotic(_) => ToolInfo {
            name: "Exotic Specimen",
            category: Category::Life,
            effect: "Places an exotic procedural creature on suitable habitat.",
            brushable: false,
        },
        Action::AwakenGrove => ToolInfo {
            name: "Awaken grove",
            category: Category::Life,
            effect: "While paused, tap one healthy rooted sprout. Costs 40 vegetation.",
            brushable: false,
        },
        Action::DeployField(choice) => ToolInfo {
            name: choice.label(),
            category: Category::Life,
            effect: choice.hint(),
            brushable: false,
        },
        Action::ShepherdPull => ToolInfo {
            name: "Shepherd Pull",
            category: Category::Life,
            effect: "Gently draws nearby wildlife toward the tapped tile.",
            brushable: false,
        },
        Action::GuideWildlife => ToolInfo {
            name: "Guide Wildlife",
            category: Category::Life,
            effect: "Choose one standard creature, then guide it through suitable adjacent tiles.",
            brushable: false,
        },
        Action::Afflict(_) => ToolInfo {
            name: "Bestiary Effect",
            category: Category::Life,
            effect: "Applies or clears a fictional aura on one live creature.",
            brushable: false,
        },
        Action::Found(c) => ToolInfo {
            name: c.name(),
            category: Category::Towns,
            effect: "Founds a new settlement with culture-specific traits and stocks.",
            brushable: false,
        },
        Action::SendSettlers(c) => ToolInfo {
            name: settler_label(c),
            category: Category::Towns,
            effect: "Dispatches a charter party to settle unclaimed land.",
            brushable: false,
        },
        Action::Fortify => ToolInfo {
            name: "Fortify",
            category: Category::Towns,
            effect: "Pays real wood and stone to fortify an existing town.",
            brushable: false,
        },
        Action::PlantCrop => ToolInfo {
            name: "Plant Crop",
            category: Category::Towns,
            effect: "Pays food to sow an owned crop plot inside town bounds.",
            brushable: false,
        },
        Action::HarvestCrop => ToolInfo {
            name: "Harvest Crop",
            category: Category::Towns,
            effect: "Reaps a mature crop plot into the owning town's stores.",
            brushable: false,
        },
        Action::AssignFarmhand => ToolInfo {
            name: "Assign Farmhand",
            category: Category::Towns,
            effect: "Orders an eligible worker to tend and harvest an owned plot.",
            brushable: false,
        },
        Action::ClearFarmhand => ToolInfo {
            name: "Clear Farmhand",
            category: Category::Towns,
            effect: "Clears a town's active farmhand assignment.",
            brushable: false,
        },
        Action::MigrateWorker => ToolInfo {
            name: "Migrate Worker",
            category: Category::Towns,
            effect: "Sends a non-leader resident with paid kit to found or join.",
            brushable: false,
        },
        Action::RecallMigrant => ToolInfo {
            name: "Recall Migrant",
            category: Category::Towns,
            effect: "Requests recall of an outbound migrant expedition.",
            brushable: false,
        },
        Action::Naval(_) => ToolInfo {
            name: "Voyage",
            category: Category::Towns,
            effect: "Dispatches a real harbor vessel across navigable water.",
            brushable: false,
        },
        Action::Caravan => ToolInfo {
            name: "Land Caravan",
            category: Category::Towns,
            effect: "Dispatches a paid overland trade caravan between towns.",
            brushable: false,
        },
        Action::RecallCaravan => ToolInfo {
            name: "Recall Caravan",
            category: Category::Towns,
            effect: "Recalls an active overland trade caravan.",
            brushable: false,
        },
        Action::BuildFootbridge(_) => ToolInfo {
            name: "Footbridge",
            category: Category::Towns,
            effect: "Builds a paid wooden crossing across narrow water.",
            brushable: false,
        },
        Action::BridgeCaravan => ToolInfo {
            name: "Bridge Caravan",
            category: Category::Towns,
            effect: "Routes a paid caravan over an active footbridge.",
            brushable: false,
        },
        Action::Uplift => ToolInfo {
            name: "Found Lantern Kin",
            category: Category::Towns,
            effect: "Charters a settlement founded by an eligible mycelial actor.",
            brushable: false,
        },
        Action::Diplomacy(_) => ToolInfo {
            name: "Diplomacy",
            category: Category::Towns,
            effect: "Issues a truce, alliance, or dissolution decree between towns.",
            brushable: false,
        },
        Action::Summon(k) => ToolInfo {
            name: k.label(),
            category: Category::Ages,
            effect: "Summons an articulated EIDOLITH calamity onto dry ground.",
            brushable: false,
        },
        Action::Inspect => ToolInfo {
            name: "Tile Survey",
            category: Category::Inspect,
            effect: "Inspects authoritative terrain, actors, and town telemetry.",
            brushable: false,
        },
        Action::Ward => ToolInfo {
            name: "Boss Ward",
            category: Category::Inspect,
            effect: "Strikes a calamity hitbox part on the tapped tile.",
            brushable: false,
        },
        Action::Drive => ToolInfo {
            name: "Drive Boss",
            category: Category::Inspect,
            effect: "Takes direct unit-vector control of Flintskitter or Cindercoil.",
            brushable: false,
        },
        Action::ReleaseControl => ToolInfo {
            name: "Release Boss",
            category: Category::Inspect,
            effect: "Returns a possessed calamity to autonomous AI control.",
            brushable: false,
        },
        Action::CalamityBurst => ToolInfo {
            name: "Calamity Burst",
            category: Category::Inspect,
            effect: "Fires an aimed 3-shot swept formation from a possessed calamity (cooldown-gated).",
            brushable: false,
        },
        Action::EditTrait(slot) => ToolInfo {
            name: slot.spec().label,
            category: Category::Inspect,
            effect: "Edits one validated ETHELIA allele for ETH1 export/import.",
            brushable: false,
        },
        Action::Wardglint => ToolInfo {
            name: "Wardglint",
            category: Category::Inspect,
            effect: "Previews and confirms a paid fortified ranged defense strike.",
            brushable: false,
        },
    }
}

fn settler_label(culture: Culture) -> &'static str {
    match culture {
        Culture::Dawnfolk => "Send Dawnfolk",
        Culture::Stonekin => "Send Stonekin",
        Culture::Verdant => "Send Verdant",
        Culture::Emberborn => "Send Emberborn",
        Culture::Rivetkin => "Send goblins",
        Culture::Mycelial => "Lantern Kin", // intentionally not a charter action
    }
}

fn columns(w: u16) -> u16 {
    if w >= 230 {
        2
    } else {
        1
    }
}
fn tabs(w: u16) -> u16 {
    if w >= 348 {
        6
    } else {
        3
    }
}
fn page_capacity([w, h]: [u16; 2]) -> usize {
    // Reserve the pager even on categories that only need one page.
    let rows = (h.saturating_sub(3 + 8 + 24 + 26 * (6 / tabs(w))) / 29).clamp(1, 3);
    usize::from(columns(w) * rows)
}

impl Hud {
    pub fn set_age_cycle_enabled(&mut self, enabled: bool) {
        self.age_cycle_enabled = enabled;
    }

    pub(crate) fn set_civic_expansion_enabled(&mut self, enabled: bool) {
        self.civic_expansion_enabled = enabled;
    }

    pub fn age_cycle_enabled(self) -> bool {
        self.age_cycle_enabled
    }

    pub(crate) fn set_goblin_charters(&mut self, enabled: bool) {
        self.goblin_charters = enabled;
        if !enabled && matches!(self.selected, Action::Found(Culture::Rivetkin) | Action::SendSettlers(Culture::Rivetkin)) {
            self.selected = Action::Inspect;
        }
    }

    pub(crate) fn set_awakening_enabled(&mut self, enabled: bool) {
        self.awakening_enabled = enabled;
        if !enabled && self.selected == Action::AwakenGrove {
            self.selected = Action::Inspect;
        }
    }

    pub fn set_scene_page_ready(&mut self, ready: bool) {
        if self.scene_page_ready == ready {
            return;
        }
        self.scene_page_ready = ready;
        if !ready {
            if self.category == Category::Life {
                self.page = 0;
            }
            if matches!(self.selected, Action::DeployField(_) | Action::AwakenGrove) {
                self.selected = Action::Inspect;
            }
        }
    }

    pub fn trait_value_permille(self) -> u16 {
        self.trait_value_permille
    }

    pub fn scene_page_ready(self) -> bool {
        self.scene_page_ready
    }

    pub fn category(self) -> Category {
        self.category
    }
    /// Presentation-only. Android can open on the unobtrusive category
    /// dock; layered powers remain selected when their palette is tucked away.
    pub fn set_dock_expanded(&mut self, expanded: bool) {
        if self.open != expanded && !expanded {
            self.finish_naval();
            self.finish_diplomacy();
            self.finish_bridge_caravan();
            self.finish_breeding();
            self.cancel_wardglint();
            self.cancel_migrant();
        }
        self.open = expanded;
    }

    pub fn selected(self) -> Action {
        self.selected
    }
    #[cfg(test)]
    pub(crate) fn category_center(self, pane: [u16; 2], cat: Category) -> Option<[f32; 2]> {
        self.layout(pane)?.buttons.into_iter().find_map(|b| {
            matches!(b.target, Target::Category(c) if c == cat)
                .then_some([b.rect.x as f32 + b.rect.w as f32 * 0.5, b.rect.y as f32 + b.rect.h as f32 * 0.5])
        })
    }
    #[cfg(test)]
    pub(crate) fn action_center(self, pane: [u16; 2], action: Action) -> Option<[f32; 2]> {
        self.layout(pane)?.buttons.into_iter().find_map(|b| {
            matches!(b.target, Target::Select(a) if a == action)
                .then_some([b.rect.x as f32 + b.rect.w as f32 * 0.5, b.rect.y as f32 + b.rect.h as f32 * 0.5])
        })
    }
    #[cfg(test)]
    pub(crate) fn next_page_center(self, pane: [u16; 2]) -> Option<[f32; 2]> {
        self.layout(pane)?.buttons.into_iter().find_map(|b| {
            matches!(b.target, Target::Next)
                .then_some([b.rect.x as f32 + b.rect.w as f32 * 0.5, b.rect.y as f32 + b.rect.h as f32 * 0.5])
        })
    }
    pub fn set_paused(&mut self, paused: bool) {
        self.cancel_wardglint();
        self.cancel_migrant();
        self.paused = paused
    }
    pub fn direction(self) -> Direction {
        self.direction
    }

    /// None retains the native size/strength of the selected power.
    /// Guiding Stream uses its independent directional reach.
    pub fn brush(self) -> Option<Brush> {
        self.brush
    }

    pub fn scatter_brush(self) -> Brush {
        self.brush().unwrap_or(Brush {
            shape: BrushShape::Disk,
            radius: 2,
            intensity: Intensity::Steady,
        })
    }

    /// Gale uses size only; direction is baked into the selected CW/CCW
    /// action. A Point brush still gives a one-tile gale radius.
    pub fn gale_radius(self) -> u8 {
        self.brush().map_or(3, |b| b.radius.clamp(1, 7))
    }

    /// Tide uses current Aim, Size and Force; its lane count does not consume
    /// the generic brush shape. A Point caster affects one lane/one edge.
    pub fn tide_spec(self, x: u16, y: u16) -> TideSpec {
        let (half_width, reach, intensity) =
            self.brush().map_or((1, 3, Intensity::Steady), |brush| {
                (
                    brush.radius.min(MAX_HALF_WIDTH),
                    brush.radius.clamp(1, MAX_REACH),
                    brush.intensity,
                )
            });
        TideSpec {
            x,
            y,
            direction: self.direction,
            half_width,
            reach,
            intensity,
        }
    }

    pub fn tornado_spec(self, x: u16, y: u16, spin: Spin) -> crate::tornadoes::StormSpec {
        let (radius, steps) = self.brush().map_or((2, 6), |b| {
            (
                b.radius.clamp(2, 4),
                match b.intensity {
                    Intensity::Gentle => 4,
                    Intensity::Steady => 6,
                    Intensity::Grand => 8,
                },
            )
        });
        crate::tornadoes::StormSpec {
            center: (x, y),
            direction: self.direction,
            spin,
            radius,
            steps,
        }
    }

    /// Aim is cardinal, Size sets the strip width and travel distance.
    /// Force changes travel distance only, not rain or chill per cell.
    pub fn skyfront_spec(self, x: u16, y: u16, kind: FrontKind) -> FrontSpec {
        let (half_width, steps) = self.brush().map_or((1, 6), |brush| {
            let length = 1 + brush.radius.saturating_mul(match brush.intensity {
                Intensity::Gentle => 1,
                Intensity::Steady => 2,
                Intensity::Grand => 3,
            });
            (
                brush.radius.min(skyfronts::MAX_HALF_WIDTH),
                length.min(skyfronts::MAX_STEPS),
            )
        });
        FrontSpec {
            x,
            y,
            direction: self.direction,
            kind,
            half_width,
            steps,
        }
    }

    pub(crate) fn siltweave_spec(self, x: u16, y: u16) -> crate::siltweave::SiltweaveSpec {
        let (radius, intensity) = self.brush().map_or((1, Intensity::Steady), |brush| {
            (
                brush.radius.min(crate::siltweave::MAX_RADIUS),
                brush.intensity,
            )
        });
        crate::siltweave::SiltweaveSpec {
            x,
            y,
            radius,
            intensity,
        }
    }

    pub(crate) fn set_silt_status(
        &mut self,
        status: Result<crate::siltweave::SiltweaveReceipt, ()>,
    ) {
        self.silt_status = Some(status);
    }

    #[cfg(test)]
    pub(crate) fn silt_test_control(self, pane: [u16; 2], menu: bool) -> ([f32; 2], bool) {
        let layout = self.layout(pane).unwrap();
        let wanted = layout.buttons.iter().find(|b| match b.target {
            Target::Category(Category::Weather) => menu,
            Target::Select(Action::Siltweave) => !menu,
            _ => false,
        });
        let button = wanted
            .or_else(|| {
                layout
                    .buttons
                    .iter()
                    .find(|b| matches!(b.target, Target::Next))
            })
            .expect("weather control or actual pager");
        (
            [
                f32::from(button.rect.x) + 1.0,
                f32::from(button.rect.y) + 1.0,
            ],
            wanted.is_some(),
        )
    }

    #[cfg(test)]
    pub(crate) fn silt_test_status(self, pane: [u16; 2]) -> Option<String> {
        self.layout(pane)?
            .buttons
            .into_iter()
            .find(|b| matches!(b.target, Target::Select(Action::Siltweave)))
            .map(|b| b.text)
    }

    pub fn naval_origin(self) -> Option<u32> {
        self.naval_origin
    }

    pub fn finish_naval(&mut self) {
        self.naval_origin = None;
    }

    /// Stage an origin without changing the world, then emit a directed
    /// command intent only for a distinct, currently inhabited destination.
    /// Keep the selection on a failed launch so the player can retry.
    pub fn naval_tap(&mut self, world: &World, x: u16, y: u16) -> NavalTap {
        let Action::Naval(purpose) = self.selected else {
            return NavalTap::Inactive;
        };
        match pick_town_pair(&mut self.naval_origin, world, x, y) {
            TownPairTap::MissingTown => NavalTap::MissingTown,
            TownPairTap::Origin(id) => NavalTap::Origin(id),
            TownPairTap::Pair(origin, destination) => NavalTap::Destination {
                purpose,
                origin,
                destination,
            },
        }
    }

    pub fn caravan_tap(&mut self, world: &World, x: u16, y: u16) -> CaravanTap {
        if self.selected != Action::Caravan {
            return CaravanTap::Inactive;
        }
        match pick_town_pair(&mut self.naval_origin, world, x, y) {
            TownPairTap::MissingTown => CaravanTap::MissingTown,
            TownPairTap::Origin(id) => CaravanTap::Origin(id),
            TownPairTap::Pair(origin, destination) => CaravanTap::Destination {
                origin,
                destination,
            },
        }
    }

    pub fn footbridge_spec(self, world: &World, x: u16, y: u16) -> Option<BridgeSpec> {
        let Action::BuildFootbridge(axis) = self.selected else {
            return None;
        };
        let wet = (x, y);
        let town = world.footbridge_sponsor(wet, axis)?;
        Some(BridgeSpec { town, wet, axis })
    }

    pub fn bridge_caravan_bridge(self) -> Option<u32> {
        self.bridge_caravan_bridge.map(|b| b.id)
    }

    pub fn bridge_caravan_origin(self) -> Option<u32> {
        self.bridge_caravan_origin
    }

    pub fn finish_bridge_caravan(&mut self) {
        self.bridge_caravan_bridge = None;
        self.bridge_caravan_origin = None;
    }

    /// First select the exact live span, then the paying origin, then a
    /// separate live destination. No world transactions before the last tap.
    /// A rejected native launch leaves the route selection available to retry.
    pub fn bridge_caravan_tap(&mut self, world: &World, x: u16, y: u16) -> BridgeCaravanTap {
        if self.selected != Action::BridgeCaravan {
            return BridgeCaravanTap::Inactive;
        }
        if self
            .bridge_caravan_bridge
            .is_some_and(|b| !world.bridge_live(b))
        {
            self.finish_bridge_caravan();
        }
        if let Some(span) = footbridge_target(world, x, y) {
            self.bridge_caravan_bridge = Some(span);
            self.bridge_caravan_origin = None;
            return BridgeCaravanTap::Bridge(span.id);
        }
        let Some(span) = self.bridge_caravan_bridge else {
            return BridgeCaravanTap::MissingBridge;
        };
        match pick_town_pair(&mut self.bridge_caravan_origin, world, x, y) {
            TownPairTap::MissingTown => BridgeCaravanTap::MissingTown,
            TownPairTap::Origin(id) => BridgeCaravanTap::Origin(id),
            TownPairTap::Pair(origin, destination) => BridgeCaravanTap::Destination {
                origin,
                destination,
                bridge: span.id,
            },
        }
    }

    pub fn diplomacy_origin(self) -> Option<u32> {
        self.diplomacy_origin
    }

    pub fn finish_diplomacy(&mut self) {
        self.diplomacy_origin = None;
    }

    /// Stage a live faction without touching the world. The caller records
    /// a native decree only once a second distinct live faction is chosen.
    pub fn diplomacy_tap(&mut self, world: &World, x: u16, y: u16) -> DiplomacyTap {
        let Action::Diplomacy(decree) = self.selected else {
            return DiplomacyTap::Inactive;
        };
        match pick_town_pair(&mut self.diplomacy_origin, world, x, y) {
            TownPairTap::MissingTown => DiplomacyTap::MissingTown,
            TownPairTap::Origin(id) => DiplomacyTap::Origin(id),
            TownPairTap::Pair(a, b) => DiplomacyTap::Destination { decree, a, b },
        }
    }

    fn brush_setting(self) -> Brush {
        self.brush.unwrap_or(Brush {
            shape: BrushShape::Disk,
            radius: 2,
            intensity: Intensity::Steady,
        })
    }

    /// Override automatic short-side scaling. Finite values quantize to
    /// tenths in 1.0..=2.8; None restores automatic sizing. Compact surfaces
    /// may constrain the effective scale to retain working controls.
    pub fn set_accessibility_scale(&mut self, scale: Option<f32>) {
        self.cancel_migrant();
        match scale {
            None => self.accessibility_scale_tenths = None,
            Some(v) if v.is_finite() => {
                self.accessibility_scale_tenths = Some((v.clamp(1.0, 2.8) * 10.0).round() as u8)
            }
            Some(_) => {}
        }
    }

    #[cfg(test)]
    pub(crate) fn wardglint_test_control(self, pane: [u16; 2], action: u8) -> ([f32; 2], bool) {
        let layout = self.layout(pane).unwrap();
        let wanted = layout.buttons.iter().find(|b| {
            matches!(
                (action, b.target),
                (0, Target::Category(Category::Inspect))
                    | (1, Target::Select(Action::Wardglint))
                    | (2, Target::Command(HudCommand::ConfirmWardglint))
                    | (3, Target::Command(HudCommand::CancelWardglint))
            )
        });
        let button = wanted
            .or_else(|| {
                layout
                    .buttons
                    .iter()
                    .find(|b| matches!(b.target, Target::Next))
            })
            .expect("visible Wardglint control or pager");
        (
            [
                f32::from(button.rect.x) + 1.0,
                f32::from(button.rect.y) + 1.0,
            ],
            wanted.is_some(),
        )
    }

    pub(crate) fn farmhand_feedback(&mut self, town: Option<u32>, notice: Option<&'static str>) {
        self.farmhand_town = town;
        self.farmhand_status = None;
        self.farmhand_notice = notice;
    }

    pub(crate) fn refresh_farmhand_status(&mut self, world: &World) {
        self.farmhand_status = self.farmhand_town.and_then(|town| {
            let order = world.farmhand(town)?;
            let plot = world
                .crops()?
                .plots()
                .iter()
                .find(|p| p.id() == order.plot && p.town() == town)?;
            let at_plot = world.civilizations().workers().iter().any(|w| {
                w.id == order.worker && w.town == town && w.hp > 0 && (w.x, w.y) == plot.tile()
            });
            Some(FarmhandStatus { order, at_plot })
        });
    }

    #[cfg(test)]
    pub(crate) fn farmhand_test_control(
        self,
        pane: [u16; 2],
        action: Option<Action>,
    ) -> ([f32; 2], bool) {
        let layout = self.layout(pane).unwrap();
        let wanted = layout.buttons.iter().find(|b| match (action, b.target) {
            (None, Target::Category(Category::Towns)) => true,
            (Some(a), Target::Select(b)) => a == b,
            _ => false,
        });
        let button = wanted
            .or_else(|| {
                layout
                    .buttons
                    .iter()
                    .find(|b| matches!(b.target, Target::Next))
            })
            .expect("farmhand tool or actual pager");
        (
            [
                f32::from(button.rect.x) + 1.0,
                f32::from(button.rect.y) + 1.0,
            ],
            wanted.is_some(),
        )
    }

    #[cfg(test)]
    pub(crate) fn farmhand_test_heading(self) -> String {
        self.active_heading()
    }

    #[cfg(test)]
    pub(crate) fn migrant_test_control(self, pane: [u16; 2], action: u8) -> ([f32; 2], bool) {
        let layout = self.layout(pane).unwrap();
        let wanted = layout.buttons.iter().find(|b| {
            matches!(
                (action, b.target),
                (0, Target::Category(Category::Towns))
                    | (1, Target::Select(Action::MigrateWorker))
                    | (2, Target::Command(HudCommand::NextMigrant))
                    | (3, Target::Command(HudCommand::SelectMigrant))
                    | (4, Target::Command(HudCommand::CancelMigrant))
                    | (5, Target::Select(Action::RecallMigrant))
                    | (6, Target::Command(HudCommand::ConfirmMigrant))
                    | (7, Target::Command(HudCommand::ToggleCivicExpansion))
            )
        });
        let found = wanted
            .or_else(|| {
                layout
                    .buttons
                    .iter()
                    .find(|b| matches!(b.target, Target::Next))
            })
            .expect("migrant control or actual pager");
        (
            [f32::from(found.rect.x) + 1.0, f32::from(found.rect.y) + 1.0],
            wanted.is_some(),
        )
    }

    #[cfg(test)]
    pub(crate) fn migrant_test_confirm_label(self, pane: [u16; 2]) -> Option<String> {
        self.layout(pane)?
            .buttons
            .into_iter()
            .find(|b| matches!(b.target, Target::Command(HudCommand::ConfirmMigrant)))
            .map(|b| b.text)
    }

    #[cfg(test)]
    pub(crate) fn civic_expansion_test_label(self, pane: [u16; 2]) -> Option<String> {
        self.layout(pane)?
            .buttons
            .into_iter()
            .find(|b| matches!(b.target, Target::Command(HudCommand::ToggleCivicExpansion)))
            .map(|b| b.text)
    }

    #[cfg(test)]
    pub(crate) fn migrant_test_pick(self) -> Option<(u32, bool)> {
        match self.migrant {
            Some(MigrantStage::Candidate(p)) => Some((p.worker, false)),
            Some(MigrantStage::Worker(p) | MigrantStage::Ready { pick: p, .. }) => {
                Some((p.worker, true))
            }
            _ => None,
        }
    }

    fn migrant_mode(self) -> bool {
        matches!(self.selected, Action::MigrateWorker | Action::RecallMigrant)
    }

    pub(crate) fn cancel_migrant(&mut self) {
        self.migrant = None;
        self.migrant_notice = None;
        self.migrant_display = None;
    }

    fn migrant_workers(
        world: &World,
        source: u32,
        tile: (u16, u16),
    ) -> impl Iterator<Item = &crate::civilizations::Worker> {
        let civ = world.civilizations();
        let leader = civ.leader(source).map(|l| l.worker_id);
        civ.workers().iter().filter(move |w| {
            w.town == source
                && (w.x, w.y) == tile
                && w.hp >= 70
                && leader.is_some_and(|id| id != w.id)
                && !civ.worker_away(w.id)
        })
    }

    fn exact_migrant_source(world: &World, origin: (u16, u16)) -> Option<u32> {
        let mut at = world
            .civilizations()
            .towns()
            .iter()
            .filter(|t| t.residents > 0 && (t.x, t.y) == origin);
        match (at.next(), at.next()) {
            (Some(t), None) => Some(t.id),
            _ => None,
        }
    }

    fn current_migrant(world: &World, pick: MigrantPick) -> bool {
        world.tick() == pick.tick
            && Self::exact_migrant_source(world, pick.origin) == Some(pick.source)
            && Self::migrant_workers(world, pick.source, pick.origin).any(|w| w.id == pick.worker)
    }

    pub(crate) fn migrant_tile(&mut self, world: &World, x: u16, y: u16) {
        use MigrantStage::*;
        self.migrant_notice = None;
        if !self.paused {
            self.cancel_migrant();
            self.migrant_notice = Some("Pause to place a migrant order.");
            return;
        }
        let tile = (x, y);
        if self.selected == Action::RecallMigrant {
            use crate::civilizations::MigrationPhase;
            self.migrant = None;
            if let Some(status) = world
                .migration_status()
                .filter(|m| m.position == Some(tile) && m.phase == MigrationPhase::Outbound)
            {
                self.migrant = Some(Recall {
                    lease: status.lease_id,
                    worker: status.worker_id,
                    tile,
                    tick: world.tick(),
                });
            } else {
                self.migrant_notice = Some("Tap the exact traveling migrant.");
            }
            return;
        }
        match self.migrant {
            None => {
                let Some(source) = Self::exact_migrant_source(world, tile) else {
                    self.migrant_notice = Some("Tap the exact source town center.");
                    return;
                };
                let Some(first) = Self::migrant_workers(world, source, tile).min_by_key(|w| w.id)
                else {
                    self.migrant_notice = Some("No eligible nonleader at town center.");
                    return;
                };
                // No actor is locked yet: this is merely the first candidate
                // displayed for explicit Next / Choose by ID.
                self.migrant = Some(Candidate(MigrantPick {
                    source,
                    worker: first.id,
                    origin: tile,
                    tick: world.tick(),
                }));
            }
            Some(Candidate(_)) => self.migrant_notice = Some("Choose the displayed worker by ID."),
            Some(Worker(pick)) | Some(Ready { pick, .. }) => {
                self.migrant = Some(Worker(pick));
                if !Self::current_migrant(world, pick) {
                    self.cancel_migrant();
                    self.migrant_notice = Some("Worker or source changed. Start again.");
                } else if world.cell(x, y).is_none()
                    || world.civilizations().owner_at(x, y).is_some()
                {
                    self.migrant_notice = Some("Tap an unclaimed destination.");
                } else if world
                    .can_launch_migration(pick.source, pick.worker, x, y)
                    .is_ok()
                {
                    self.migrant = Some(Ready { pick, target: tile });
                } else {
                    self.migrant_notice = Some("Native town, worker or route not ready.");
                }
            }
            Some(Recall { .. }) => self.cancel_migrant(),
        }
    }

    pub(crate) fn choose_migrant(&mut self, world: &World, next: bool) {
        let Some(MigrantStage::Candidate(pick)) = self.migrant else {
            return;
        };
        self.migrant_notice = None;
        if !self.paused
            || self.selected != Action::MigrateWorker
            || !Self::current_migrant(world, pick)
        {
            self.cancel_migrant();
            self.migrant_notice = Some("Candidate changed. Select source again.");
            return;
        }
        if next {
            let ids = || Self::migrant_workers(world, pick.source, pick.origin).map(|w| w.id);
            let worker = ids()
                .filter(|&id| id > pick.worker)
                .min()
                .or_else(|| ids().min())
                .unwrap_or(pick.worker);
            self.migrant = Some(MigrantStage::Candidate(MigrantPick { worker, ..pick }));
        } else {
            self.migrant = Some(MigrantStage::Worker(pick));
        }
    }

    pub(crate) fn confirm_migrant(&mut self, world: &World) -> Option<crate::journal::Command> {
        use crate::{civilizations::MigrationPhase, journal::Command};
        let pending = self.migrant;
        self.cancel_migrant();
        if !self.paused {
            return None;
        }
        match pending {
            Some(MigrantStage::Ready {
                pick,
                target: (x, y),
            }) if self.selected == Action::MigrateWorker
                && Self::current_migrant(world, pick)
                && world.civilizations().owner_at(x, y).is_none()
                && world
                    .can_launch_migration(pick.source, pick.worker, x, y)
                    .is_ok() =>
            {
                Some(Command::LaunchMigrant {
                    source: pick.source,
                    worker: pick.worker,
                    x,
                    y,
                })
            }
            Some(MigrantStage::Recall {
                lease,
                worker,
                tile,
                tick,
            }) if self.selected == Action::RecallMigrant
                && world.tick() == tick
                && world.migration_status().is_some_and(|m| {
                    m.lease_id == lease
                        && m.worker_id == worker
                        && m.position == Some(tile)
                        && m.phase == MigrationPhase::Outbound
                }) =>
            {
                Some(Command::RecallMigrant(lease))
            }
            _ => {
                self.migrant_notice = Some("Migrant order changed or no longer ready.");
                None
            }
        }
    }

    pub(crate) fn refresh_migrant_status(&mut self, world: &World) {
        use crate::civilizations::MigrationPhase::*;
        self.migrant_display = world.migration_status().map(|m| MigrantDisplay {
            lease: m.lease_id,
            worker: m.worker_id,
            phase: match m.phase {
                Outbound => "Traveling",
                RecallRequested => "Recall requested",
                Returning => "Returning",
                Held => "Held",
            },
        });
    }

    fn visible_entries(self) -> Vec<Entry> {
        let mut items = entries(self.category, self.paused, self.scene_page_ready);
        if self.category == Category::Towns && self.goblin_charters {
            items.extend([
                (Target::Select(Action::Found(Culture::Rivetkin)), "Found goblins"),
                (Target::Select(Action::SendSettlers(Culture::Rivetkin)), settler_label(Culture::Rivetkin)),
            ]);
        }
        if self.category == Category::Life && self.scene_page_ready && self.awakening_enabled {
            items.push((Target::Select(Action::AwakenGrove), "Awaken grove"));
        }
        if self.category == Category::Towns && self.migrant_mode() && self.paused {
            use HudCommand::*;
            match self.migrant {
                Some(MigrantStage::Candidate(_)) => items.extend([
                    (Target::Command(NextMigrant), "Next worker"),
                    (Target::Command(SelectMigrant), "Choose worker"),
                ]),
                Some(MigrantStage::Ready { .. } | MigrantStage::Recall { .. }) => {
                    items.push((Target::Command(ConfirmMigrant), "Confirm"))
                }
                _ => (),
            }
            if self.migrant.is_some() {
                items.push((Target::Command(CancelMigrant), "Cancel migrant"));
            }
        }
        if self.category == Category::Towns && self.migrant_mode() {
            // Status text mirrors a render-time read-only copy; its slot is
            // unconditional in this mode so painted and touch layouts agree.
            items.push((Target::Status, "Migrant status"));
        }
        items
    }

    pub(crate) fn cancel_wardglint(&mut self) {
        self.wardglint = None;
        self.wardglint_notice = None;
    }

    pub(crate) fn wardglint_tile(&mut self, world: &World, x: u16, y: u16) {
        use WardglintStage::*;
        self.wardglint_notice = None;
        if !self.paused {
            self.cancel_wardglint();
            self.wardglint_notice = Some("Pause before choosing a ward.");
            return;
        }
        let civ = world.civilizations();
        let terrain = |x, y| world.cell(x, y);
        let tick = world.tick();
        match self.wardglint {
            None => {
                let Some(unit) = civ.wardglint_unit_at((x, y)) else {
                    self.wardglint_notice = Some("Tap one present fort defender.");
                    return;
                };
                if civ.wardglint_emitter(unit, terrain) == Ok(unit) {
                    self.wardglint = Some(Emitter { unit, tick });
                } else {
                    self.wardglint_notice = Some("Needs a ready fort defender and wood.");
                }
            }
            Some(Emitter { unit, tick: picked }) => {
                if tick != picked || civ.wardglint_unit_at(unit.tile) != Some(unit) {
                    self.cancel_wardglint();
                    self.wardglint_notice = Some("Defender changed. Select again.");
                    return;
                }
                let Some(target) = civ.wardglint_unit_at((x, y)) else {
                    self.wardglint_notice = Some("Tap one present hostile worker.");
                    return;
                };
                let request = crate::wardglint::Request {
                    town: unit.town,
                    defender: unit.id,
                    hostile: target.id,
                };
                if let Ok(plan) = civ.preview_wardglint(request, terrain) {
                    self.wardglint = Some(Ready {
                        emitter: unit,
                        target,
                        tick,
                        plan,
                    });
                } else {
                    self.wardglint_notice = Some("No ward path. Choose another hostile.");
                }
            }
            Some(Ready { .. }) => {
                self.cancel_wardglint();
                self.wardglint_notice = Some("Ward cleared. Select a defender.");
            }
        }
    }

    pub(crate) fn confirm_wardglint(
        &mut self,
        world: &World,
    ) -> Option<(crate::wardglint::Request, [crate::wardglint::Tile; 2])> {
        let ready = self.wardglint;
        self.cancel_wardglint();
        let Some(WardglintStage::Ready {
            emitter,
            target,
            tick,
            plan,
        }) = ready
        else {
            return None;
        };
        let civ = world.civilizations();
        if self.selected == Action::Wardglint
            && self.paused
            && world.tick() == tick
            && civ.wardglint_unit_at(emitter.tile) == Some(emitter)
            && civ.wardglint_unit_at(target.tile) == Some(target)
            && civ.preview_wardglint(plan.request, |x, y| world.cell(x, y)) == Ok(plan)
        {
            Some((plan.request, [emitter.tile, target.tile]))
        } else {
            self.wardglint_notice = Some("Ward changed. Select again.");
            None
        }
    }

    pub(crate) fn finish_breeding(&mut self) {
        self.breeding_parents = [None; 2];
        self.breeding_notice = None;
    }

    /// The first two terrain taps select exact IDs only, never a nearest or
    /// lowest-ID substitute. The third tap asks the native owner to breed.
    pub(crate) fn breeding_tap(&mut self, world: &World, x: u16, y: u16) -> Option<[u64; 2]> {
        use eidolith_ethelia::blueprint::DevelopmentalStage::MatureAdult;
        let bestiary = world.bestiary();
        let adult = |id| {
            bestiary
                .get(id)
                .filter(|a| a.health > 0 && a.organism().blueprint.stage == MatureAdult)
        };
        self.breeding_notice = None;
        if self
            .breeding_parents
            .into_iter()
            .flatten()
            .any(|id| adult(id).is_none())
        {
            self.finish_breeding();
            self.breeding_notice = Some("Parent unavailable. Tap one adult.");
            return None;
        }
        if let [Some(a), Some(b)] = self.breeding_parents {
            // No cached coordinates: World::breed checks current positions,
            // ancestry, nursery habitat, occupancy and budget.
            return Some([a, b]);
        }
        let mut at = bestiary
            .individuals()
            .filter(|a| a.health > 0 && (a.x, a.y) == (x, y));
        let (Some(actor), None) = (at.next(), at.next()) else {
            self.breeding_notice = Some("Tap a tile with one live adult.");
            return None;
        };
        if world.field().is_some_and(|field| {
            field
                .individuals()
                .any(|other| other.health() > 0 && other.tile() == (x, y))
        }) || world.exotics().is_some_and(|exotics| {
            exotics
                .individuals()
                .any(|other| other.health > 0 && (other.x, other.y) == (x, y))
        }) {
            self.breeding_notice = Some("Tap a tile with one live adult.");
            return None;
        }
        if actor.organism().blueprint.stage != MatureAdult {
            self.breeding_notice = Some("Only mature adults can pair.");
            return None;
        }
        if let Some(a) = self.breeding_parents[0].and_then(adult) {
            if a.id == actor.id
                || a.kind != actor.kind
                || a.organism().blueprint.key.species_id_code()
                    != actor.organism().blueprint.key.species_id_code()
            {
                self.breeding_notice = Some("Tap a different adult of the same species.");
                return None;
            }
            self.breeding_parents[1] = Some(actor.id);
        } else {
            self.breeding_parents[0] = Some(actor.id);
        }
        None
    }

    pub(crate) fn breeding_nursery_rejected(&mut self) {
        self.breeding_notice = Some("Nursery rejected. Retry or tap Pair to cancel.");
    }

    #[cfg(test)]
    pub(crate) fn breeding_test_control(self, pane: [u16; 2]) -> ([f32; 2], bool) {
        let layout = self.layout(pane).unwrap();
        let target = if self.category == Category::Life {
            layout
                .buttons
                .iter()
                .find(|b| matches!(b.target, Target::Select(Action::Breed)))
                .or_else(|| {
                    layout
                        .buttons
                        .iter()
                        .find(|b| matches!(b.target, Target::Next))
                })
        } else {
            layout
                .buttons
                .iter()
                .find(|b| matches!(b.target, Target::Category(Category::Life)))
        }
        .unwrap();
        (
            [
                f32::from(target.rect.x) + 1.0,
                f32::from(target.rect.y) + 1.0,
            ],
            matches!(target.target, Target::Select(Action::Breed)),
        )
    }

    pub fn effective_scale(self, pane: [u16; 2]) -> f32 {
        self.transform(pane).map_or(1.0, |t| t.scale)
    }

    fn transform(self, pane: [u16; 2]) -> Option<HudTransform> {
        HudTransform::new(pane, self.accessibility_scale_tenths)
    }

    fn layout(self, pane: [u16; 2]) -> Option<Layout> {
        let transform = self.transform(pane)?;
        let mut layout = self.logical_layout(transform.logical)?;
        layout.backing = transform.rect(layout.backing);
        layout.heading = layout.heading.map(|heading| transform.rect(heading));
        for b in &mut layout.buttons {
            b.rect = transform.rect(b.rect);
        }
        Some(layout)
    }

    fn active_heading(self) -> String {
        use Action::*;
        let name = match self.selected {
            Power(p) => powers::CATALOG
                .iter()
                .find(|item| item.power == p)
                .map_or("Power", |item| item.name),
            StarfallScatter => "Starfall scatter",
            Paint(m) => match m {
                EntropyMaterial::Soil => "Paint soil",
                EntropyMaterial::Sand => "Paint sand",
                EntropyMaterial::Stone => "Paint stone",
                EntropyMaterial::Timber => "Paint timber",
                _ => "Paint material",
            },
            Biome(p) => p.label(),
            Gale(Spin::Clockwise) => "Clockwise gale",
            Gale(Spin::CounterClockwise) => "Counterclockwise gale",
            Spawn(k) => k.label(),
            Breed => "Pair wildlife",
            SpawnExotic(r) => r.label(),
            DeployField(choice) => choice.label(),
            AwakenGrove => "Awaken grove",
            Rune(Rule::Life, _) => "Rune life",
            Rune(Rule::Parity, _) => "Rune parity",
            ClearRune => "Clear rune",
            ShepherdPull => "Shepherd pull",
            GuideWildlife => "Guide wildlife",
            RuneOfChance => "Rune of chance",
            Aethermire => "Aethermire",
            TideCall => "Tide call",
            Siltweave => "Siltweave",
            Skyfront(FrontKind::Rain) => "Rain front",
            Skyfront(FrontKind::Snow) => "Snow front",
            Tornado(Spin::Clockwise) => "Tornado clockwise",
            Tornado(Spin::CounterClockwise) => "Tornado counterclockwise",
            Found(c) => c.name(),
            SendSettlers(c) => settler_label(c),
            Fortify => "Fortify",
            Wardglint => "Wardglint",
            PlantCrop => "Plant crop",
            HarvestCrop => "Harvest crop",
            AssignFarmhand => "Assign farmhand",
            ClearFarmhand => "Clear farmhand",
            MigrateWorker => "Migrate worker",
            RecallMigrant => "Recall migrant",
            Naval(VoyagePurpose::Migration) => "Migration",
            Naval(VoyagePurpose::Raid) => "Raid",
            Naval(VoyagePurpose::Supply) => "Supply voyage",
            Naval(VoyagePurpose::Siege) => "Naval siege",
            Caravan => "Land caravan",
            BuildFootbridge(BridgeAxis::EastWest) => "Bridge E-W",
            BuildFootbridge(BridgeAxis::NorthSouth) => "Bridge N-S",
            BridgeCaravan => "Bridge caravan",
            Uplift => "Found Lantern Kin",
            RecallCaravan => "Recall caravan",
            Diplomacy(Decree::Truce) => "Truce",
            Diplomacy(Decree::Alliance) => "Alliance",
            Diplomacy(Decree::Dissolve) => "Dissolve pact",
            Summon(k) => k.label(),
            Ward => "Ward",
            Drive => "Drive",
            ReleaseControl => "Release",
            Afflict(AfflictionEffect::PrismBind) => "Prism bind",
            Afflict(AfflictionEffect::LanternSurge) => "Lantern surge",
            Afflict(AfflictionEffect::Clear) => "Clear effect",
            Afflict(AfflictionEffect::Wardlight) => "Wardlight",
            Afflict(AfflictionEffect::Dreamhold) => "Dreamhold",
            EditTrait(slot) => trait_label(slot),
            Inspect => "Survey",
            MagmaVent => "Magma vent",
            CalamityBurst => "Calamity burst",
        };
        if matches!(self.selected, EditTrait(_)) {
            return format!("{name} {}%: Tap live beast", self.trait_value_permille / 10);
        }
        if self.selected == Wardglint {
            if let Some(text) = self.wardglint_notice {
                return text.into();
            }
            if !self.paused {
                return "Wardglint: Pause to select".into();
            }
            return match self.wardglint {
                None => "Wardglint: Tap one fort defender".into(),
                Some(WardglintStage::Emitter { unit, .. }) => {
                    format!("#{}: Tap one hostile worker", unit.id)
                }
                Some(WardglintStage::Ready {
                    emitter,
                    target,
                    plan,
                    ..
                }) => {
                    format!(
                        "#{} to #{} · {} wood · Confirm ward",
                        emitter.id, target.id, plan.cost
                    )
                }
            };
        }
        if self.selected == Breed {
            if let Some(notice) = self.breeding_notice {
                return notice.into();
            }
            return match self.breeding_parents {
                [Some(a), Some(b)] => format!("#{a} + #{b}: Tap nearby nursery"),
                [Some(a), None] => format!("#{a}: Tap same-species adult"),
                _ => "Pair wildlife: Tap one adult".into(),
            };
        }
        if matches!(self.selected, AssignFarmhand | ClearFarmhand) {
            if let Some(notice) = self.farmhand_notice {
                return notice.into();
            }
            if let Some(FarmhandStatus { order, at_plot }) = self.farmhand_status {
                let location = if at_plot { "on plot" } else { "away" };
                return format!(
                    "Worker #{} · plot #{} · {location}",
                    order.worker, order.plot
                );
            }
            if let Some(town) = self.farmhand_town {
                return format!("Town #{town}: No active farmhand");
            }
        }
        if self.migrant_mode() {
            if let Some(notice) = self.migrant_notice {
                return notice.into();
            }
            if !self.paused {
                return "Migrant orders: Pause to select".into();
            }
            if let Some(stage) = self.migrant {
                return match stage {
                    MigrantStage::Candidate(pick) => {
                        format!("Town #{} · Choose worker #{}", pick.source, pick.worker)
                    }
                    MigrantStage::Worker(pick) => {
                        format!("Worker #{} · Tap unclaimed site", pick.worker)
                    }
                    MigrantStage::Ready { pick, .. } => {
                        format!("Send #{} · kit: 8 food / 4 wood", pick.worker)
                    }
                    MigrantStage::Recall { lease, worker, .. } => {
                        format!("Recall #{} · worker #{}", lease, worker)
                    }
                };
            }
            if let Some(m) = self.migrant_display {
                return format!("Migrant #{} · worker #{} · {}", m.lease, m.worker, m.phase);
            }
        }
        if self.selected == Siltweave {
            return match self.silt_status {
                Some(Ok(receipt)) => format!(
                    "Silt {} mu · {} sources / {} banks",
                    receipt.settled_mu, receipt.source_tiles, receipt.bank_tiles
                ),
                Some(Err(())) => "No shallow silt with an eligible bank".into(),
                None => {
                    let spec = self.siltweave_spec(0, 0);
                    format!(
                        "Siltweave: Tap shallows · disk {} · {:?}",
                        spec.radius, spec.intensity
                    )
                }
            };
        }
        let hint = match self.selected {
            Naval(_) | Caravan if self.naval_origin.is_some() => "Tap destination town",
            Caravan => "Tap trade origin",
            BuildFootbridge(_) => "Tap shallow channel",
            BridgeCaravan if self.bridge_caravan_origin.is_some() => "Tap destination town",
            BridgeCaravan if self.bridge_caravan_bridge.is_some() => "Tap trade origin",
            BridgeCaravan => "Tap live bridge",
            Uplift => "Tap a healthy adult Lantern Mycelith",
            StarfallScatter => "Scatters wildlife only on cut tiles",
            RecallCaravan => "Tap outbound caravan",
            Naval(_) => "Tap origin town",
            Diplomacy(_) if self.diplomacy_origin.is_some() => "Tap second town",
            Diplomacy(_) => "Tap first town",
            Afflict(_) => "Tap a live creature",
            GuideWildlife => "Pick wildlife, tap neighbors, tap it again to stop",
            DeployField(choice) => choice.hint(),
            AwakenGrove => "Pause and tap a rooted sprout · 40 vegetation",
            Ward | ReleaseControl => "Tap boss part",
            Drive => "Tap calamity to steer",
            TideCall => "Aim then tap existing water",
            Siltweave => "Tap shallow silt",
            Skyfront(_) | Tornado(_) => "Aim then tap to start",
            SendSettlers(_) => "Travels before founding",
            Fortify => "Tap an owned town",
            PlantCrop => "Tap owned soil",
            HarvestCrop => "Tap a mature plot",
            AssignFarmhand => "Tap one owned plot",
            ClearFarmhand => "Tap town center with an order",
            MigrateWorker => "Tap exact source center",
            RecallMigrant => "Tap exact traveling migrant",
            _ => "Tap world",
        };
        format!("{name} / {hint}")
    }

    fn logical_layout(self, pane: [u16; 2]) -> Option<Layout> {
        let [w, h] = pane;
        if w < 144 || h < 116 {
            return None;
        }
        let width = w.min(668);
        let x = (w - width) / 2;
        let menu_w = width - 12;
        let tabs = tabs(width);
        let tab_rows = 6 / tabs;
        let tab_h = 26;
        let line = 29;
        let columns = columns(width);
        let all = self.visible_entries();
        let count = page_capacity(pane);
        let pages = (all.len().saturating_sub(1) / count) + 1;
        let page = self.page.min(pages - 1);
        let visible = &all[page * count..((page + 1) * count).min(all.len())];
        let rows = ((visible.len() + usize::from(columns) - 1) / usize::from(columns)) as u16;
        let pager = self.open && pages > 1;
        let heading_h = if self.open && w >= 330 && h >= 240 {
            22
        } else {
            0
        };
        let panel_h = (8
            + heading_h
            + tab_rows * tab_h
            + if self.open {
                rows * line + if pager { 24 } else { 0 }
            } else {
                0
            })
        .min(h - 3);
        let backing = Rect {
            x,
            y: h - panel_h - 3,
            w: width,
            h: panel_h,
        };
        let heading = (heading_h != 0).then_some(Rect {
            x: x + 6,
            y: backing.y + 4,
            w: menu_w - 3,
            h: heading_h.saturating_sub(3),
        });
        let mut buttons = Vec::with_capacity(16);

        let item = |index: u16, nc: u16, top: u16, rh: u16| {
            let col = index % nc;
            let row = index / nc;
            let left = col * menu_w / nc;
            let right = (col + 1) * menu_w / nc;
            Rect {
                x: x + 6 + left,
                y: top + row * rh,
                w: right - left - 3,
                h: rh - 3,
            }
        };
        if self.open {
            for (i, &(target, label)) in visible.iter().enumerate() {
                let text = match target {
                    Target::Select(Action::Naval(purpose))
                        if self.selected == Action::Naval(purpose) =>
                    {
                        if self.naval_origin.is_some() {
                            "Pick arrival".into()
                        } else {
                            "Pick origin".into()
                        }
                    }
                    Target::Select(Action::Caravan) if self.selected == Action::Caravan => {
                        if self.naval_origin.is_some() {
                            "Pick trade town".into()
                        } else {
                            "Pick trade origin".into()
                        }
                    }
                    Target::Select(Action::BridgeCaravan)
                        if self.selected == Action::BridgeCaravan =>
                    {
                        if self.bridge_caravan_origin.is_some() {
                            "Pick trade town".into()
                        } else if self.bridge_caravan_bridge.is_some() {
                            "Pick trade origin".into()
                        } else {
                            "Pick live bridge".into()
                        }
                    }
                    Target::Select(Action::Diplomacy(decree))
                        if self.selected == Action::Diplomacy(decree) =>
                    {
                        if self.diplomacy_origin.is_some() {
                            "Pick second".into()
                        } else {
                            "Pick first".into()
                        }
                    }
                    Target::Direction => match self.direction {
                        Direction::North => "Aim N",
                        Direction::East => "Aim E",
                        Direction::South => "Aim S",
                        Direction::West => "Aim W",
                    }
                    .into(),
                    Target::Shape => match self.brush.map(|b| b.shape) {
                        None => "Shape auto",
                        Some(BrushShape::Point) => "Shape point",
                        Some(BrushShape::Disk) => "Shape disk",
                        Some(BrushShape::Ring) => "Shape ring",
                        Some(BrushShape::Scatter) => "Shape scatter",
                    }
                    .into(),
                    Target::Radius => self
                        .brush
                        .map_or_else(|| "Size auto".into(), |b| format!("Size {}", b.radius)),
                    Target::Intensity => match self.brush.map(|b| b.intensity) {
                        None => "Force auto",
                        Some(Intensity::Gentle) => "Force gentle",
                        Some(Intensity::Steady) => "Force steady",
                        Some(Intensity::Grand) => "Force grand",
                    }
                    .into(),
                    Target::Command(HudCommand::ToggleAgeCycle) => if self.age_cycle_enabled {
                        "Auto ages On"
                    } else {
                        "Auto ages Off"
                    }
                    .into(),
                    Target::Command(HudCommand::SelectMigrant) => match self.migrant {
                        Some(MigrantStage::Candidate(pick)) => format!("Choose #{}", pick.worker),
                        _ => label.into(),
                    },
                    Target::Command(HudCommand::ConfirmMigrant) => match self.migrant {
                        Some(MigrantStage::Ready { pick, .. }) => {
                            format!("Send #{} 8F/4W", pick.worker)
                        }
                        Some(MigrantStage::Recall { lease, .. }) => format!("Recall #{}", lease),
                        _ => label.into(),
                    },
                    Target::Status if label == "Migrant status" => {
                        self.migrant_display.map_or_else(
                            || "No active migrant".into(),
                            |m| format!("{} #{}", m.phase, m.worker),
                        )
                    }
                    Target::Command(HudCommand::ToggleCivicExpansion) => {
                        if self.civic_expansion_enabled {
                            "Civic expansion On"
                        } else {
                            "Civic expansion Off"
                        }
                        .into()
                    }
                    Target::Select(Action::Siltweave) => match self.silt_status {
                        Some(Ok(report)) => format!("Silt {} mu", report.settled_mu),
                        Some(Err(())) => "Silt: No deposit".into(),
                        None if self.selected == Action::Siltweave => {
                            format!("Silt r{}", self.siltweave_spec(0, 0).radius)
                        }
                        None => label.into(),
                    },
                    Target::TraitValue => format!("Trait {}%", self.trait_value_permille / 10),
                    _ => label.into(),
                };
                buttons.push(Button {
                    rect: item(i as u16, columns, backing.y + 4 + heading_h, line),
                    text,
                    target,
                });
            }
            if pager {
                let top = backing.y + 4 + heading_h + rows * line;
                buttons.push(Button {
                    rect: item(0, 3, top, 23),
                    text: "Prev".into(),
                    target: Target::Prev,
                });
                buttons.push(Button {
                    rect: item(1, 3, top, 23),
                    text: format!("{}/{}", page + 1, pages),
                    target: Target::Status,
                });
                buttons.push(Button {
                    rect: item(2, 3, top, 23),
                    text: "Next".into(),
                    target: Target::Next,
                });
            }
        }
        let tab_top = backing.y + backing.h - tab_rows * tab_h - 3;
        for (i, cat) in Category::ALL.into_iter().enumerate() {
            buttons.push(Button {
                rect: item(i as u16, tabs, tab_top, tab_h),
                text: cat.label().into(),
                target: Target::Category(cat),
            });
        }
        // Very narrow/short landscape windows may not fit every row. Keep
        // bottom tabs/pager first; never allow clipped planet-facing hits.
        buttons.retain(|b| {
            b.rect.y + b.rect.h <= pane[1] - 3
                && (matches!(b.target, Target::Category(_)) || b.rect.y + b.rect.h <= tab_top)
        });
        Some(Layout {
            backing,
            heading,
            buttons,
        })
    }

    /// True anywhere on the same clipped HUD backing used to route taps,
    /// including gaps between buttons. This never handles an input event.
    pub(crate) fn captures_point(self, pane: [u16; 2], point: [f32; 2]) -> bool {
        self.layout(pane)
            .is_some_and(|view| view.backing.contains(point[0], point[1]))
    }

    /// Top of the rendered backing; aiming overlays reserve this bottom band.
    pub(crate) fn backing_top(self, pane: [u16; 2]) -> f32 {
        self.layout(pane)
            .map_or(f32::from(pane[1]), |layout| f32::from(layout.backing.y))
    }

    pub(crate) fn backing_bounds(self, pane: [u16; 2]) -> Option<[u16; 4]> {
        let Rect { x, y, w, h } = self.layout(pane)?.backing;
        Some([x, y, x + w, y + h])
    }

    /// Conservative clipping against the exact visible backing bounds.
    /// A segment touching the panel edge is blocked, including corner grazes.
    pub(crate) fn intersects_segment(self, pane: [u16; 2], a: [f32; 2], b: [f32; 2]) -> bool {
        let Some(layout) = self.layout(pane) else {
            return false;
        };
        let rect = layout.backing;
        let min = [f64::from(rect.x), f64::from(rect.y)];
        let max = [min[0] + f64::from(rect.w), min[1] + f64::from(rect.h)];
        let (mut enter, mut exit) = (0.0f64, 1.0f64);
        for i in 0..2 {
            let start = f64::from(a[i]);
            let delta = f64::from(b[i]) - start;
            if delta == 0.0 {
                if start < min[i] || start > max[i] {
                    return false;
                }
                continue;
            }
            let near = (min[i] - start) / delta;
            let far = (max[i] - start) / delta;
            enter = enter.max(near.min(far));
            exit = exit.min(near.max(far));
            if enter > exit {
                return false;
            }
        }
        true
    }

    #[cfg(test)]
    pub(crate) fn select_for_pick_test(&mut self, action: Action) {
        self.selected = action;
    }

    pub fn tap(&mut self, pane: [u16; 2], x: f32, y: f32) -> HudHit {
        let Some(layout) = self.layout(pane) else {
            return HudHit::Outside;
        };
        if !layout.backing.contains(x, y) {
            return HudHit::Outside;
        }
        let Some(b) = layout.buttons.iter().find(|b| b.rect.contains(x, y)) else {
            return HudHit::Consumed;
        };
        match b.target {
            Target::Category(cat) => {
                if self.category != cat {
                    self.silt_status = None;
                }
                if self.migrant_mode() {
                    self.cancel_migrant();
                    self.selected = Action::Inspect;
                }
                if matches!(
                    self.selected,
                    Action::AssignFarmhand | Action::ClearFarmhand
                ) && self.category != cat
                {
                    self.farmhand_feedback(None, None);
                    self.selected = Action::Inspect;
                }
                self.cancel_wardglint();
                if self.selected == Action::Wardglint {
                    self.selected = Action::Inspect;
                }
                if self.selected == Action::Breed {
                    self.finish_breeding();
                    self.selected = Action::Inspect;
                }
                if self.category == cat {
                    self.open = !self.open;
                } else {
                    self.finish_bridge_caravan();
                    self.category = cat;
                    self.open = true;
                }
                self.page = 0;
            }
            Target::Select(action) => {
                self.silt_status = None;
                self.cancel_migrant();
                self.farmhand_feedback(None, None);
                self.cancel_wardglint();
                // Retapping Pair wildlife is an explicit cancel/restart.
                self.finish_breeding();
                if self.selected != action
                    || matches!(
                        action,
                        Action::Naval(_)
                            | Action::Diplomacy(_)
                            | Action::Caravan
                            | Action::BridgeCaravan
                    )
                {
                    self.finish_naval();
                    self.finish_diplomacy();
                    self.finish_bridge_caravan();
                }
                self.selected = action;
            }
            Target::Command(cmd) => return HudHit::Command(cmd),
            Target::Direction => {
                self.direction = match self.direction {
                    Direction::North => Direction::East,
                    Direction::East => Direction::South,
                    Direction::South => Direction::West,
                    Direction::West => Direction::North,
                }
            }
            Target::Shape => {
                let old = self.brush_setting();
                self.brush = match self.brush.map(|b| b.shape) {
                    None => Some(Brush {
                        shape: BrushShape::Point,
                        radius: 0,
                        ..old
                    }),
                    Some(BrushShape::Point) => Some(Brush {
                        shape: BrushShape::Disk,
                        radius: 2,
                        ..old
                    }),
                    Some(BrushShape::Disk) => Some(Brush {
                        shape: BrushShape::Ring,
                        ..old
                    }),
                    Some(BrushShape::Ring) => Some(Brush {
                        shape: BrushShape::Scatter,
                        ..old
                    }),
                    Some(BrushShape::Scatter) => None,
                };
            }
            Target::Radius => {
                self.silt_status = None;
                let mut brush = self.brush_setting();
                brush.radius = self.brush.map_or(2, |old| (old.radius + 1) % 7);
                if brush.radius == 0 {
                    brush.shape = BrushShape::Point;
                } else if brush.shape == BrushShape::Point {
                    brush.shape = BrushShape::Disk;
                }
                self.brush = Some(brush);
            }
            Target::Intensity => {
                self.silt_status = None;
                let mut brush = self.brush_setting();
                brush.intensity = match self.brush.map(|b| b.intensity) {
                    None | Some(Intensity::Grand) => Intensity::Gentle,
                    Some(Intensity::Gentle) => Intensity::Steady,
                    Some(Intensity::Steady) => Intensity::Grand,
                };
                self.brush = Some(brush);
            }
            Target::TraitValue => {
                self.trait_value_permille = match self.trait_value_permille {
                    0 => 500,
                    500 => 1000,
                    _ => 0,
                };
            }
            Target::Next => {
                let count = page_capacity(self.transform(pane).expect("visible layout").logical);
                let pages = (self.visible_entries().len().saturating_sub(1) / count) + 1;
                self.page = (self.page.min(pages - 1) + 1) % pages;
            }
            Target::Prev => {
                let count = page_capacity(self.transform(pane).expect("visible layout").logical);
                let pages = (self.visible_entries().len().saturating_sub(1) / count) + 1;
                self.page = (self.page.min(pages - 1) + pages - 1) % pages;
            }
            Target::Status => (),
        }
        HudHit::Consumed
    }

    pub fn dispatch(
        &mut self,
        world: &mut World,
        x: u16,
        y: u16,
    ) -> Result<ActionResult, WorldError> {
        let old = world.cell(x, y).ok_or(WorldError::OutOfBounds)?;
        let tick = world.tick();
        Ok(match self.selected {
            Action::Power(power) => {
                let input = PowerInput {
                    tick,
                    x,
                    y,
                    power,
                    direction: self.direction,
                };
                let receipt = match self.brush() {
                    Some(b) => powers::apply_shaped(world, input, b.shape, b.radius, b.intensity)?,
                    None => powers::apply(world, input)?,
                };
                ActionResult::Changed(receipt)
            }
            Action::StarfallScatter => {
                let b = self.scatter_brush();
                ActionResult::StarfallScattered(world.starfall_scatter(
                    x,
                    y,
                    b.shape,
                    b.radius,
                    b.intensity,
                )?)
            }
            Action::Paint(material) => {
                world.apply(Input {
                    tick,
                    x,
                    y,
                    tool: Tool::Paint(material),
                })?;
                ActionResult::Changed(powers::PowerReceipt {
                    changed: u16::from(world.cell(x, y) != Some(old)),
                    blocked: false,
                })
            }
            Action::Biome(profile) => ActionResult::BiomePainted(world.paint_biome(profile, x, y)?),
            Action::Gale(spin) => ActionResult::Gale(world.gale(x, y, self.gale_radius(), spin)?),
            Action::Breed => match self.breeding_tap(world, x, y) {
                Some([a, b]) => match world.breed(a, b, x, y) {
                    Ok(id) => {
                        self.finish_breeding();
                        ActionResult::Creature(id)
                    }
                    Err(_) => {
                        self.breeding_nursery_rejected();
                        ActionResult::Rejected
                    }
                },
                None => ActionResult::Rejected,
            },
            Action::Spawn(kind) => world
                .spawn(kind, x, y)
                .map_or(ActionResult::Rejected, ActionResult::Creature),
            Action::SpawnExotic(recipe) => {
                ActionResult::ExoticCreature(world.spawn_exotic(recipe, x, y)?)
            }
            Action::AwakenGrove => ActionResult::Rejected, // only the portable journal owns this action
            Action::DeployField(choice) => {
                if !self.scene_page_ready {
                    return Ok(ActionResult::Rejected);
                }
                let design = choice.design(world.seed(), world.tick(), x, y);
                ActionResult::FieldDeployed(world.deploy_specimen(
                    choice.entry(),
                    choice.stage(),
                    design,
                    x,
                    y,
                )?)
            }
            Action::Rune(rule, stamp) => {
                let (origin, size) =
                    rune_window(world.side(), x, y).ok_or(WorldError::OutOfBounds)?;
                ActionResult::RunesSeeded(world.seed_runes(origin, size, rule, stamp)?)
            }
            Action::ClearRune => ActionResult::RunesCleared(world.clear_runes()),
            Action::ShepherdPull => ActionResult::Pulled(godcraft::shepherd_pull(world, x, y)?),
            Action::GuideWildlife => ActionResult::Rejected, // Live WorldUi owns the ID and journal.
            Action::RuneOfChance => ActionResult::Chance(godcraft::rune_of_chance(world, x, y)?),
            Action::Aethermire => ActionResult::Aethermire(world.cast_mire(x, y)?),
            Action::TideCall => ActionResult::Tide(world.cast_tide(self.tide_spec(x, y))?),
            Action::Siltweave => ActionResult::Rejected, // portable journal owns this command
            Action::MagmaVent | Action::CalamityBurst => ActionResult::Rejected, // portable ABJ8 journal owns these commands
            Action::Tornado(spin) => {
                ActionResult::Tornado(world.cast_tornado(self.tornado_spec(x, y, spin))?)
            }
            Action::Skyfront(kind) => {
                ActionResult::Skyfront(world.cast_skyfront(self.skyfront_spec(x, y, kind))?)
            }
            Action::Found(culture) => world
                .found(culture, x, y)
                .map_or(ActionResult::Rejected, ActionResult::Settlement),
            Action::SendSettlers(culture) => {
                ActionResult::Settlers(world.send_settlers(culture, x, y)?)
            }
            // This explicit command is journal-only, never raw HUD dispatch.
            Action::Wardglint
            | Action::AssignFarmhand
            | Action::ClearFarmhand
            | Action::MigrateWorker
            | Action::RecallMigrant => ActionResult::Rejected,
            Action::Fortify => {
                let Some(town) = town_target(world, x, y) else {
                    return Ok(ActionResult::Rejected);
                };
                world.build_fort(town)?;
                ActionResult::Fortified(town)
            }
            Action::PlantCrop => {
                let Some(town) = crop_town_target(world, x, y) else {
                    return Ok(ActionResult::Rejected);
                };
                ActionResult::CropPlanted(world.plant_crop(town, x, y)?)
            }
            Action::HarvestCrop => {
                let Some(plot) = crop_target(world, x, y) else {
                    return Ok(ActionResult::Rejected);
                };
                ActionResult::CropHarvested(world.harvest_crop(plot)?)
            }
            Action::Naval(_) => match self.naval_tap(world, x, y) {
                NavalTap::Origin(id) => ActionResult::NavalOrigin(id),
                NavalTap::Destination {
                    purpose,
                    origin,
                    destination,
                } => {
                    match purpose {
                        VoyagePurpose::Migration => world.launch_voyage(origin, destination)?,
                        VoyagePurpose::Raid => world.launch_raid(origin, destination)?,
                        VoyagePurpose::Supply => world.launch_supply(origin, destination)?,
                        VoyagePurpose::Siege => world.launch_siege(origin, destination)?,
                    }
                    self.finish_naval();
                    ActionResult::NavalLaunched(purpose)
                }
                NavalTap::Inactive | NavalTap::MissingTown => ActionResult::Rejected,
            },
            Action::Uplift => {
                let Some(id) = uplift_target(world, x, y) else {
                    return Ok(ActionResult::Rejected);
                };
                ActionResult::Chartered(world.uplift(id, x, y)?)
            }
            Action::Caravan => match self.caravan_tap(world, x, y) {
                CaravanTap::Origin(id) => ActionResult::CaravanOrigin(id),
                CaravanTap::Destination {
                    origin,
                    destination,
                } => {
                    let id = world.launch_caravan(origin, destination)?;
                    self.finish_naval();
                    ActionResult::CaravanLaunched(id)
                }
                CaravanTap::Inactive | CaravanTap::MissingTown => ActionResult::Rejected,
            },
            Action::BuildFootbridge(_) => {
                let Some(spec) = self.footbridge_spec(world, x, y) else {
                    return Ok(ActionResult::Rejected);
                };
                ActionResult::FootbridgeBuilt(world.build_footbridge(spec)?)
            }
            Action::BridgeCaravan => match self.bridge_caravan_tap(world, x, y) {
                BridgeCaravanTap::Bridge(id) => ActionResult::BridgeSelected(id),
                BridgeCaravanTap::Origin(id) => ActionResult::BridgeCaravanOrigin(id),
                BridgeCaravanTap::Destination {
                    origin,
                    destination,
                    bridge,
                } => {
                    let id = world.launch_bridge_caravan(origin, destination, bridge)?;
                    self.finish_bridge_caravan();
                    ActionResult::BridgeCaravanLaunched(id)
                }
                BridgeCaravanTap::Inactive
                | BridgeCaravanTap::MissingBridge
                | BridgeCaravanTap::MissingTown => ActionResult::Rejected,
            },
            Action::RecallCaravan => {
                let Some(id) = caravan_target(world, x, y) else {
                    return Ok(ActionResult::Rejected);
                };
                world.cancel_caravan(id)?;
                ActionResult::CaravanRecalled(id)
            }
            Action::Diplomacy(_) => match self.diplomacy_tap(world, x, y) {
                DiplomacyTap::Origin(id) => ActionResult::DiplomacyOrigin(id),
                DiplomacyTap::Destination { decree, a, b } => {
                    world.decree(a, b, decree)?;
                    self.finish_diplomacy();
                    ActionResult::Decreed(decree)
                }
                DiplomacyTap::Inactive | DiplomacyTap::MissingTown => ActionResult::Rejected,
            },
            Action::Summon(kind) => ActionResult::Summoned(world.summon(kind, x, y)?),
            Action::Ward => {
                let Some(id) = ward_target(world, x, y) else {
                    return Ok(ActionResult::Rejected);
                };
                ActionResult::Warded(world.ward(id, x, y)?)
            }
            Action::Drive => {
                let v020 = world.ruleset() == crate::Ruleset::V020;
                if world.calamities().encounters().iter().any(|e| {
                    e.boss.action_state != BossActionState::Defeated
                        && (v020 || e.kind == CalamityKind::Flintskitter)
                }) {
                    ActionResult::Control(ControlRequest::DriveTile { x, y })
                } else {
                    ActionResult::Rejected
                }
            }
            Action::ReleaseControl => drive_target(world, x, y)
                .map_or(ActionResult::Rejected, |id| {
                    ActionResult::Control(ControlRequest::Release { id })
                }),
            Action::EditTrait(slot) => {
                let Some(id) = creature_target(world, x, y) else {
                    return Ok(ActionResult::Rejected);
                };
                let value_permille = self.trait_value_permille();
                world.edit_trait(id, slot as u8, value_permille)?;
                ActionResult::TraitEdited {
                    id,
                    slot,
                    value_permille,
                }
            }
            Action::Afflict(effect) => {
                let Some(id) = creature_target(world, x, y) else {
                    return Ok(ActionResult::Rejected);
                };
                world.cast_affliction(id, effect)?;
                ActionResult::Afflicted(id)
            }
            Action::Inspect => ActionResult::Inspection {
                cell: old,
                creature: creature_target(world, x, y),
                town: world
                    .civilizations()
                    .towns()
                    .iter()
                    .filter(|t| (t.x, t.y) == (x, y))
                    .map(|t| t.id)
                    .min(),
            },
        })
    }

    pub fn build(self, pane: [u16; 2], age: Age, quads: &mut Vec<LumenQuadInstance>) -> usize {
        let Some(transform) = self.transform(pane) else {
            return 0;
        };
        let Some(layout) = self.logical_layout(transform.logical) else {
            return 0;
        };
        let start = quads.len();
        let (accent, symbol) = self.category.theme();
        // One continuous bezel rather than solid squares and bright borders.
        // The procedural pieces share the same physical input rectangle.
        chamfered(quads, layout.backing, 5, [0.19, 0.23, 0.25, 0.82]);
        let face = inset(layout.backing, 1);
        chamfered(quads, face, 4, [0.032, 0.048, 0.066, 0.92]);
        gradient(
            quads,
            inset(face, 4),
            [0.069, 0.099, 0.118, 0.44],
            [0.026, 0.040, 0.064, 0.20],
        );
        let handle_w = u16::min(40, layout.backing.w / 5);
        paint(
            quads,
            Rect {
                x: layout.backing.x + (layout.backing.w - handle_w) / 2,
                y: layout.backing.y + 1,
                w: handle_w,
                h: 1,
            },
            shade(accent, 0.53, 0.88),
        );
        if let Some(rect) = layout.heading {
            glyph(
                quads,
                rect.x + 7,
                rect.y + 6,
                symbol,
                with_alpha(accent, 0.90),
            );
            text(
                quads,
                Rect {
                    x: rect.x + 20,
                    w: rect.w - 25,
                    ..rect
                },
                &self.active_heading(),
                [0.88, 0.91, 0.88, 1.0],
            );
            paint(
                quads,
                Rect {
                    x: rect.x + 5,
                    y: rect.y + rect.h - 1,
                    w: rect.w - 10,
                    h: 1,
                },
                [0.32, 0.40, 0.40, 0.26],
            );
        }
        for b in layout.buttons {
            let active = match b.target {
                Target::Category(cat) => cat == self.category,
                Target::Select(action) => action == self.selected,
                Target::Command(HudCommand::SetAge(a)) => a == age,
                Target::Command(HudCommand::ToggleAgeCycle) => self.age_cycle_enabled,
                Target::Command(HudCommand::ToggleCivicExpansion) => self.civic_expansion_enabled,
                Target::Command(HudCommand::ConfirmWardglint) => {
                    matches!(self.wardglint, Some(WardglintStage::Ready { .. }))
                }
                Target::Shape | Target::Radius | Target::Intensity => self.brush.is_some(),
                _ => false,
            };
            let (tab_ink, tab_symbol) = match b.target {
                Target::Category(c) => {
                    let (ink, s) = c.theme();
                    (ink, Some(s))
                }
                _ => (accent, None),
            };
            let face = inset(b.rect, 2);
            if active {
                chamfered(quads, face, 3, [0.086, 0.153, 0.17, 0.91]);
                gradient(
                    quads,
                    inset(face, 3),
                    shade(tab_ink, 0.34, 0.51),
                    [0.060, 0.110, 0.13, 0.18],
                );
                paint(
                    quads,
                    Rect {
                        x: face.x + 3,
                        y: face.y + 3,
                        w: 1,
                        h: face.h - 6,
                    },
                    with_alpha(tab_ink, 0.86),
                );
            } else if tab_symbol.is_none() && !matches!(b.target, Target::Status) {
                chamfered(quads, face, 3, [0.075, 0.106, 0.136, 0.54]);
            }
            if tab_symbol.is_some() {
                // One small category cue preserves an at-a-glance color key;
                // unselected categories no longer have full colored blocks.
                paint(
                    quads,
                    Rect {
                        x: b.rect.x + (b.rect.w - 10) / 2,
                        y: b.rect.y + b.rect.h - 3,
                        w: 10,
                        h: 1,
                    },
                    with_alpha(tab_ink, 0.95),
                );
            }
            let mut label_rect = b.rect;
            if let Some(mark) = tab_symbol.filter(|_| b.rect.w >= 72) {
                glyph(
                    quads,
                    b.rect.x + 6,
                    b.rect.y + 7,
                    mark,
                    with_alpha(tab_ink, 0.95),
                );
                label_rect.x += 15;
                label_rect.w -= 15;
            }
            text(
                quads,
                label_rect,
                &b.text,
                if active {
                    [0.84, 0.96, 0.89, 1.0]
                } else {
                    [0.77, 0.84, 0.86, 1.0]
                },
            );
        }
        for quad in &mut quads[start..] {
            transform.quad(quad);
        }
        quads.len() - start
    }
}

fn with_alpha([r, g, b]: [f32; 3], a: f32) -> [f32; 4] {
    [r, g, b, a]
}
fn shade([r, g, b]: [f32; 3], amount: f32, alpha: f32) -> [f32; 4] {
    [
        0.025 + r * amount,
        0.035 + g * amount,
        0.056 + b * amount,
        alpha,
    ]
}

/// Five compact hand-authored abstract rune rows, compressed into spans.
fn glyph(quads: &mut Vec<LumenQuadInstance>, x: u16, y: u16, rows: [u8; 5], color: [f32; 4]) {
    for (row, bits) in rows.into_iter().enumerate() {
        let mut col = 0;
        while col < 5 {
            if bits & (16 >> col) == 0 {
                col += 1;
                continue;
            }
            let start = col;
            while col < 5 && bits & (16 >> col) != 0 {
                col += 1;
            }
            paint(
                quads,
                Rect {
                    x: x + start,
                    y: y + row as u16,
                    w: col - start,
                    h: 1,
                },
                color,
            );
        }
    }
}

fn inset(r: Rect, n: u16) -> Rect {
    let n = n.min(r.w / 2).min(r.h / 2);
    Rect {
        x: r.x + n,
        y: r.y + n,
        w: r.w - 2 * n,
        h: r.h - 2 * n,
    }
}

fn chamfered(quads: &mut Vec<LumenQuadInstance>, r: Rect, corner: u16, color: [f32; 4]) {
    let reach = corner.min(r.w / 2).min(r.h / 2);
    paint(
        quads,
        Rect {
            y: r.y + reach,
            h: r.h - 2 * reach,
            ..r
        },
        color,
    );
    for row in 0..reach {
        let trim = reach - row;
        let mut strip = Rect {
            x: r.x + trim,
            y: r.y + row,
            w: r.w - 2 * trim,
            h: 1,
        };
        paint(quads, strip, color);
        strip.y = r.y + r.h - 1 - row;
        paint(quads, strip, color);
    }
}
fn paint(quads: &mut Vec<LumenQuadInstance>, r: Rect, color: [f32; 4]) {
    gradient(quads, r, color, color);
}
fn gradient(
    quads: &mut Vec<LumenQuadInstance>,
    r: Rect,
    [red, green, blue, alpha]: [f32; 4],
    bottom: [f32; 4],
) {
    if r.w == 0 || r.h == 0 {
        return;
    }
    quads.push(LumenQuadInstance {
        x0: r.x.into(),
        y0: r.y.into(),
        x1: (r.x + r.w).into(),
        y1: (r.y + r.h).into(),
        u0: 0.,
        v0: 0.,
        u1: 1.,
        v1: 1.,
        tr: red,
        tg: green,
        tb: blue,
        ta: alpha,
        br: bottom[0],
        bg: bottom[1],
        bb: bottom[2],
        ba: bottom[3],
        flags: 0,
    });
}

fn text(quads: &mut Vec<LumenQuadInstance>, r: Rect, s: &str, color: [f32; 4]) {
    let max_chars = usize::from((r.w.saturating_sub(6)) / 6);
    if max_chars == 0 || r.h < 7 {
        return;
    }
    // Preserve the 5×7 native atlas, but never slice UTF-8 at a byte
    // boundary. Normalize punctuation for the actual supported glyphs.
    let mut chars = s.chars().map(|c| match c {
        '·' | '•' | '…' => '.',
        '→' | '›' => '>',
        '–' | '—' => '-',
        c if c.is_ascii() => c,
        _ => '?',
    });
    let mut visible: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() && max_chars >= 4 {
        visible.truncate(max_chars - 3); // normalized ASCII
        visible.push_str("...");
    }
    let n = visible.len();
    if n == 0 {
        return;
    }
    let scale = if n * 12 + 8 <= usize::from(r.w) && r.h >= 18 {
        2
    } else {
        1
    };
    let advance = n * 6;
    let mut mask = ImageRgba::new(advance, 7, [0; 4]);
    mask.draw_text(0, 0, &visible, 1, [255; 4]);
    let left = r.x + (r.w - u16::try_from(advance * scale).unwrap()) / 2;
    let top = r.y + (r.h - (7 * scale) as u16) / 2;
    // Turn each horizontal glyph span into one solid quad at final scale.
    for y in 0..7 {
        let mut x = 0;
        while x < advance {
            if mask.data[(y * advance + x) * 4 + 3] == 0 {
                x += 1;
                continue;
            }
            let first = x;
            while x < advance && mask.data[(y * advance + x) * 4 + 3] != 0 {
                x += 1;
            }
            paint(
                quads,
                Rect {
                    x: left + (first * scale) as u16,
                    y: top + (y * scale) as u16,
                    w: ((x - first) * scale) as u16,
                    h: scale as u16,
                },
                color,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Preset;
    fn hit(target: TargetMatching, hud: &mut Hud, pane: [u16; 2]) -> HudHit {
        let layout = hud.layout(pane).unwrap();
        let b = layout.buttons.iter().find(|b| target.0(b.target)).unwrap();
        hud.tap(pane, f32::from(b.rect.x) + 0.5, f32::from(b.rect.y) + 0.5)
    }
    struct TargetMatching(fn(Target) -> bool);

    #[test]
    fn compact_dock_releases_map_and_retains_selected_tool_on_both_fold_surfaces() {
        for pane in [[320, 440], [1080, 2320], [2152, 2076]] {
            let mut hud = Hud {
                selected: Action::Siltweave,
                ..Hud::default()
            };
            let full = hud.layout(pane).unwrap();
            hud.set_dock_expanded(false);
            assert_eq!(hud.selected(), Action::Siltweave);
            let dock = hud.layout(pane).unwrap();
            assert_eq!(dock.buttons.len(), 6);
            assert!(dock.backing.h * 2 < full.backing.h);
            let point = [
                f32::from(full.backing.x) + 10.0,
                f32::from(full.backing.y) + 10.0,
            ];
            assert!(!hud.captures_point(pane, point));
            assert_eq!(hud.tap(pane, point[0], point[1]), HudHit::Outside);
            assert_eq!(
                hit(
                    TargetMatching(|t| matches!(t, Target::Category(Category::Weather))),
                    &mut hud,
                    pane
                ),
                HudHit::Consumed
            );
            assert!(hud.open);
            assert_eq!(hud.selected(), Action::Siltweave);
        }
    }

    #[test]
    fn dock_face_quads_and_clipped_unicode_labels_stay_inside_their_targets() {
        let hud = Hud::default();
        let pane = [320, 440];
        let bounds = hud.layout(pane).unwrap().backing;
        let mut quads = Vec::new();
        assert!(hud.build(pane, Age::Stillglass, &mut quads) < 1500);
        assert!(quads.iter().any(|q| q.tr != q.br || q.tg != q.bg));
        assert!(quads.iter().all(|q| q.x0 >= f32::from(bounds.x)
            && q.y0 >= f32::from(bounds.y)
            && q.x1 <= f32::from(bounds.x + bounds.w)
            && q.y1 <= f32::from(bounds.y + bounds.h)));
        let r = Rect {
            x: 10,
            y: 20,
            w: 36,
            h: 25,
        };
        quads.clear();
        text(&mut quads, r, "ABCD·π → status", [1.0; 4]);
        assert!(!quads.is_empty());
        assert!(quads
            .iter()
            .all(|q| q.x0 >= 10.0 && q.y0 >= 20.0 && q.x1 <= 46.0 && q.y1 <= 45.0));
    }

    #[test]
    fn narrow_and_fold_layouts_keep_every_category_and_paginated_action_reachable() {
        for pane in [
            [144, 116],
            [222, 260],
            [440, 190],
            [1024, 768],
            [2152, 1076],
        ] {
            let mut hud = Hud::default();
            for cat in Category::ALL {
                let tab = hud
                    .layout(pane)
                    .unwrap()
                    .buttons
                    .into_iter()
                    .find(|b| matches!(b.target,Target::Category(c) if c==cat))
                    .unwrap();
                if !(hud.category == cat && hud.open) {
                    assert_eq!(
                        hud.tap(pane, tab.rect.x.into(), tab.rect.y.into()),
                        HudHit::Consumed
                    );
                }
                let mut labels = Vec::new();
                let desired = entries(cat, hud.paused, hud.scene_page_ready).len();
                for _ in 0..=desired {
                    let l = hud.layout(pane).unwrap();
                    for b in &l.buttons {
                        if matches!(
                            b.target,
                            Target::Select(_)
                                | Target::Command(_)
                                | Target::Direction
                                | Target::Shape
                                | Target::Radius
                                | Target::Intensity
                                | Target::TraitValue
                        ) && !labels.contains(&b.text)
                        {
                            labels.push(b.text.clone());
                        }
                    }
                    if labels.len() == desired {
                        break;
                    }
                    assert_eq!(
                        hit(
                            TargetMatching(|t| matches!(t, Target::Next)),
                            &mut hud,
                            pane
                        ),
                        HudHit::Consumed
                    );
                }
                assert_eq!(labels.len(), desired, "{pane:?} {cat:?}");
                let mut quads = Vec::new();
                let count = hud.build(pane, Age::Stillglass, &mut quads);
                assert_eq!(count, quads.len());
                assert!(count > 100 && count < 1500);
                assert!(quads.iter().all(|q| q.flags == 0
                    && q.x0 >= 0.
                    && q.y0 >= 0.
                    && q.x1 <= f32::from(pane[0])
                    && q.y1 <= f32::from(pane[1])
                    && q.x1 > q.x0
                    && q.y1 > q.y0));
                assert_eq!(hud.tap(pane, -1., 12.), HudHit::Outside);
                let l = hud.layout(pane).unwrap();
                assert_eq!(
                    hud.tap(pane, l.backing.x.into(), l.backing.y.into()),
                    HudHit::Consumed
                );
            }
        }
    }

    #[test]
    fn hud_selection_and_commands_act_on_real_world() {
        let pane = [420, 390];
        let mut hud = Hud::default();
        let mut w = World::new(21, Preset::BoxWorld, 32).unwrap();
        let before = w.cell(17, 17).unwrap();
        assert!(
            matches!(hud.dispatch(&mut w,17,17).unwrap(),ActionResult::Inspection{cell,..} if cell==before)
        );
        assert_eq!(
            hit(
                TargetMatching(|t| matches!(t, Target::Select(Action::Power(Power::RaiseBench)))),
                &mut hud,
                pane
            ),
            HudHit::Consumed
        );
        assert!(
            matches!(hud.dispatch(&mut w,17,17).unwrap(),ActionResult::Changed(p) if p.changed>0)
        );
        assert!(w.cell(17, 17).unwrap().elevation_cm > before.elevation_cm);
        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Ages))),
            &mut hud,
            pane,
        );
        let age = hit(
            TargetMatching(|t| matches!(t, Target::Command(HudCommand::SetAge(Age::Veilrain)))),
            &mut hud,
            pane,
        );
        assert_eq!(age, HudHit::Command(HudCommand::SetAge(Age::Veilrain)));
        if let HudHit::Command(cmd) = age {
            assert!(run_command(&mut w, cmd).unwrap());
        }
        assert_eq!(w.age(), Age::Veilrain);
        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Inspect))),
            &mut hud,
            pane,
        );
        let cmd = hit(
            TargetMatching(|t| matches!(t, Target::Command(HudCommand::Step))),
            &mut hud,
            pane,
        );
        if let HudHit::Command(cmd) = cmd {
            assert!(run_command(&mut w, cmd).unwrap());
        }
        assert_eq!(w.tick(), 1);
    }
    #[test]
    fn brush_controls_set_real_ring_and_strength_in_the_replay_journal() {
        use crate::journal::{Command, Journal, Receipt};
        let pane = [420, 390];
        let mut hud = Hud::default();
        assert_eq!(hud.brush(), None);
        hit(
            TargetMatching(|t| matches!(t, Target::Shape)),
            &mut hud,
            pane,
        );
        assert_eq!(hud.brush().unwrap().radius, 0);
        hit(
            TargetMatching(|t| matches!(t, Target::Shape)),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Shape)),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Radius)),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Intensity)),
            &mut hud,
            pane,
        );
        assert_eq!(
            hud.brush(),
            Some(Brush {
                shape: BrushShape::Ring,
                radius: 3,
                intensity: Intensity::Grand
            })
        );
        let l = hud.layout(pane).unwrap();
        for wanted in ["Shape ring", "Size 3", "Force grand"] {
            assert!(l.buttons.iter().any(|b| b.text == wanted));
        }
        hit(
            TargetMatching(|t| matches!(t, Target::Select(Action::Power(Power::RaiseBench)))),
            &mut hud,
            pane,
        );
        let seed = 21;
        let mut w = World::new(seed, Preset::BoxWorld, 32).unwrap();
        let mut j = Journal::new(seed, Preset::BoxWorld, 32).unwrap();
        let before = w.cell(17, 17).unwrap();
        let outer = w.cell(20, 17).unwrap();
        let receipt = j
            .commit(
                &mut w,
                Command::Power {
                    x: 17,
                    y: 17,
                    power: Power::RaiseBench,
                    direction: hud.direction(),
                    brush: hud.brush(),
                },
            )
            .unwrap();
        assert!(matches!(receipt,Receipt::Power(p) if p.changed > 0));
        assert_eq!(w.cell(17, 17).unwrap(), before);
        assert_eq!(
            w.cell(20, 17).unwrap().elevation_cm,
            outer.elevation_cm + 180
        );
        let (_, reopened) = Journal::reopen(&j.encode()).unwrap();
        assert_eq!(
            reopened.canonical_bytes().unwrap(),
            w.canonical_bytes().unwrap()
        );
        let mut separate = World::new(seed, Preset::BoxWorld, 32).unwrap();
        assert!(
            matches!(hud.dispatch(&mut separate,17,17).unwrap(),ActionResult::Changed(p) if p.changed>0)
        );
        let mut custom = World::new(seed, Preset::BoxWorld, 32).unwrap();
        powers::apply_shaped(
            &mut custom,
            PowerInput {
                tick: 0,
                x: 17,
                y: 17,
                power: Power::RaiseBench,
                direction: hud.direction(),
            },
            BrushShape::Ring,
            3,
            Intensity::Grand,
        )
        .unwrap();
        assert_eq!(
            separate.canonical_bytes().unwrap(),
            custom.canonical_bytes().unwrap()
        );
    }
    #[test]
    fn ward_and_affliction_tools_act_only_on_live_world_targets() {
        let pane = [420, 390];
        let mut hud = Hud::default();
        let mut w = World::new_with_ruleset(21, Preset::BoxWorld, 64, crate::Ruleset::V020).unwrap();
        let life = hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Life))),
            &mut hud,
            pane,
        );
        assert_eq!(life, HudHit::Consumed);
        let p = hit(
            TargetMatching(|t| matches!(t, Target::Next)),
            &mut hud,
            pane,
        );
        assert_eq!(p, HudHit::Consumed);
        hit(
            TargetMatching(|t| {
                matches!(
                    t,
                    Target::Select(Action::Afflict(AfflictionEffect::PrismBind))
                )
            }),
            &mut hud,
            pane,
        );
        assert_eq!(hud.dispatch(&mut w, 1, 1).unwrap(), ActionResult::Rejected);
        let (x, y) = (32, 32);
        w.surface
            .set_cell(
                32,
                32,
                EntropyCell {
                    material: EntropyMaterial::Soil,
                    vegetation_mu: 300,
                    ..EntropyCell::default()
                },
            )
            .unwrap();
        let creature = w.spawn(Kind::VerdantStag, x, y).unwrap();
        assert_eq!(creature_target(&w, x, y), Some(creature));
        assert_eq!(
            hud.dispatch(&mut w, x, y).unwrap(),
            ActionResult::Afflicted(creature)
        );
        assert_eq!(
            w.bestiary()
                .get(creature)
                .unwrap()
                .affliction()
                .unwrap()
                .effect,
            AfflictionEffect::PrismBind
        );
        hit(
            TargetMatching(|t| {
                matches!(
                    t,
                    Target::Select(Action::Afflict(AfflictionEffect::LanternSurge))
                )
            }),
            &mut hud,
            pane,
        );
        assert_eq!(
            hud.dispatch(&mut w, x, y).unwrap(),
            ActionResult::Afflicted(creature)
        );
        assert_eq!(
            w.bestiary()
                .get(creature)
                .unwrap()
                .affliction()
                .unwrap()
                .effect,
            AfflictionEffect::LanternSurge
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Next)),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| {
                matches!(t, Target::Select(Action::Afflict(AfflictionEffect::Clear)))
            }),
            &mut hud,
            pane,
        );
        assert_eq!(
            hud.dispatch(&mut w, x, y).unwrap(),
            ActionResult::Afflicted(creature)
        );
        assert!(w.bestiary().get(creature).unwrap().affliction().is_none());

        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Ages))),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Next)),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| {
                matches!(t, Target::Select(Action::Summon(CalamityKind::Cindercoil)))
            }),
            &mut hud,
            pane,
        );
        let ActionResult::Summoned(boss) = hud.dispatch(&mut w, x, y).unwrap() else {
            panic!("no native summon");
        };
        hit(
            TargetMatching(|t| {
                matches!(
                    t,
                    Target::Select(Action::Summon(CalamityKind::Flintskitter))
                )
            }),
            &mut hud,
            pane,
        );
        w.surface
            .set_cell(
                44,
                44,
                EntropyCell {
                    material: EntropyMaterial::Soil,
                    ..EntropyCell::default()
                },
            )
            .unwrap();
        assert!(matches!(hud.dispatch(&mut w,44,44),Ok(ActionResult::Summoned(id)) if id != boss));
        assert_eq!(ward_target(&w, 1, 1), None);
        let target = (0..64)
            .flat_map(|y| (0..64).map(move |x| (x, y)))
            .find(|&(x, y)| ward_target(&w, x, y) == Some(boss))
            .unwrap();
        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Inspect))),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Select(Action::Ward))),
            &mut hud,
            pane,
        );
        assert_eq!(hud.dispatch(&mut w, 1, 1).unwrap(), ActionResult::Rejected);
        assert!(matches!(
            hud.dispatch(&mut w, target.0, target.1),
            Ok(ActionResult::Warded(_))
        ));
    }
    #[test]
    fn drive_controls_only_resolve_live_flintskitter_and_return_typed_intents() {
        let pane = [420, 390];
        let mut hud = Hud::default();
        let mut w = World::new_with_ruleset(21, Preset::BoxWorld, 64, crate::Ruleset::V020).unwrap();
        for (x, y) in [(23, 23), (44, 44)] {
            w.surface
                .set_cell(
                    x,
                    y,
                    EntropyCell {
                        material: EntropyMaterial::Soil,
                        ..EntropyCell::default()
                    },
                )
                .unwrap();
        }
        let coil = w.summon(CalamityKind::Cindercoil, 23, 23).unwrap();
        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Inspect))),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Select(Action::Drive))),
            &mut hud,
            pane,
        );
        assert_eq!(ward_target(&w, 23, 23), Some(coil));
        assert_eq!(drive_target(&w, 23, 23), Some(coil));
        assert_eq!(
            hud.dispatch(&mut w, 23, 23).unwrap(),
            ActionResult::Control(ControlRequest::DriveTile { x: 23, y: 23 })
        );
        let flint = w.summon(CalamityKind::Flintskitter, 44, 44).unwrap();
        assert_eq!(drive_target(&w, 44, 44), Some(flint));
        let state = w.canonical_bytes().unwrap();
        assert_eq!(
            hud.dispatch(&mut w, 43, 44).unwrap(),
            ActionResult::Control(ControlRequest::DriveTile { x: 43, y: 44 })
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Select(Action::ReleaseControl))),
            &mut hud,
            pane,
        );
        assert_eq!(
            hud.dispatch(&mut w, 23, 23).unwrap(),
            ActionResult::Control(ControlRequest::Release { id: coil })
        );
        assert_eq!(
            hud.dispatch(&mut w, 44, 44).unwrap(),
            ActionResult::Control(ControlRequest::Release { id: flint })
        );
        assert_eq!(w.canonical_bytes().unwrap(), state);
    }
    #[test]
    fn fold_scaling_improves_real_glyphs_and_preserves_exact_tap_bounds() {
        let mut hud = Hud::default();
        let cover = [1080, 2320];
        let fold = [2152, 2076];
        let compact = [144, 116];
        assert_eq!(hud.effective_scale(compact), 1.0);
        assert!(hud.effective_scale(cover) > 1.45);
        assert_eq!(hud.effective_scale(fold), 2.8);

        let logical = [670, 600];
        let mut small = Vec::new();
        let mut large = Vec::new();
        hud.build(logical, Age::Stillglass, &mut small);
        hud.build(fold, Age::Stillglass, &mut large);
        let thickest_glyph = |quads: &[LumenQuadInstance]| {
            quads
                .iter()
                .filter(|q| q.tr == 0.78 || q.tr == 0.84)
                .map(|q| (q.y1 - q.y0) as u16)
                .max()
                .unwrap()
        };
        assert_eq!(thickest_glyph(&small), 2);
        assert!(thickest_glyph(&large) >= 5);
        assert!(large.iter().all(|q| [q.x0, q.y0, q.x1, q.y1]
            .into_iter()
            .all(|edge| edge.fract() == 0.0)));
        assert!(large.iter().all(|q| q.x0 >= 0.0
            && q.y0 >= 0.0
            && q.x1 <= f32::from(fold[0])
            && q.y1 <= f32::from(fold[1])));

        for pane in [compact, cover, fold] {
            for cat in Category::ALL {
                let layout = hud.layout(pane).unwrap();
                let b = layout
                    .buttons
                    .iter()
                    .find(|b| matches!(b.target,Target::Category(c) if c==cat))
                    .unwrap();
                let mut frame = Vec::new();
                hud.build(pane, Age::Stillglass, &mut frame);
                // The glass dock deliberately insets its artwork. Verify the
                // real category accent stays inside the full-size hit target.
                let [r, g, blue] = cat.theme().0;
                assert!(frame.iter().any(|q| {
                    [q.tr, q.tg, q.tb, q.ta] == [r, g, blue, 0.95]
                        && q.x0 >= f32::from(b.rect.x)
                        && q.y0 >= f32::from(b.rect.y)
                        && q.x1 <= f32::from(b.rect.x + b.rect.w)
                        && q.y1 <= f32::from(b.rect.y + b.rect.h)
                }), "visible inset accent for {cat:?} at {pane:?}");
                assert_eq!(
                    hud.tap(
                        pane,
                        f32::from(layout.backing.x),
                        f32::from(layout.backing.y) - 0.5
                    ),
                    HudHit::Outside
                );
                assert_eq!(
                    hud.tap(pane, f32::from(b.rect.x), f32::from(b.rect.y)),
                    HudHit::Consumed
                );
                assert_eq!(hud.category(), cat);
                // The right/lower pixel remains tappable despite visibly
                // inset corners, with the outside boundary still excluded.
                let right = f32::from(b.rect.x + b.rect.w);
                let bottom = f32::from(b.rect.y + b.rect.h);
                assert!(b.rect.contains(right - 0.5, bottom - 0.5));
                assert!(!b.rect.contains(right, bottom - 0.5));
                assert!(!b.rect.contains(right - 0.5, bottom));
                assert_eq!(hud.tap(pane, right - 0.5, bottom - 0.5), HudHit::Consumed);
                assert_eq!(hud.category(), cat);
            }
        }
        hud.set_accessibility_scale(Some(1.3));
        assert_eq!(hud.effective_scale(fold), 1.3);
        hud.set_accessibility_scale(Some(f32::NAN));
        assert_eq!(hud.effective_scale(fold), 1.3);
        hud.set_accessibility_scale(Some(10.0));
        assert_eq!(hud.effective_scale(compact), 1.0);
        hud.set_accessibility_scale(None);
        assert_eq!(hud.effective_scale(fold), 2.8);
    }
    #[test]
    fn exotic_and_rune_menu_tools_execute_actual_world_commands() {
        fn paged(hud: &mut Hud, pane: [u16; 2], test: fn(Target) -> bool) {
            for _ in 0..8 {
                if hud
                    .layout(pane)
                    .unwrap()
                    .buttons
                    .iter()
                    .any(|b| test(b.target))
                {
                    assert_eq!(hit(TargetMatching(test), hud, pane), HudHit::Consumed);
                    return;
                }
                hit(TargetMatching(|t| matches!(t, Target::Next)), hud, pane);
            }
            panic!("paged action missing");
        }
        let mut hud = Hud::default();
        let pane = [420, 390];
        let mut w = World::new(8, Preset::BoxWorld, 32).unwrap();
        let fertile = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 350,
            ..EntropyCell::default()
        };
        for y in 23..32 {
            for x in 23..32 {
                w.surface.set_cell(x, y, fertile).unwrap();
            }
        }
        paged(&mut hud, pane, |t| {
            matches!(t, Target::Select(Action::Rune(Rule::Life, Stamp::Blinker)))
        });
        assert_eq!(rune_window(32, 31, 31), Some(([24, 24], [8, 8])));
        assert_eq!(rune_window(32, 0, 0), Some(([0, 0], [8, 8])));
        assert_eq!(rune_window(32, 32, 0), None);
        assert_eq!(
            hud.dispatch(&mut w, 31, 31).unwrap(),
            ActionResult::RunesSeeded(3)
        );
        assert!(w.runes().is_active(28, 28));
        paged(&mut hud, pane, |t| {
            matches!(t, Target::Select(Action::Rune(Rule::Parity, Stamp::Cross)))
        });
        assert_eq!(
            hud.dispatch(&mut w, 31, 31).unwrap(),
            ActionResult::RunesSeeded(5)
        );
        paged(&mut hud, pane, |t| {
            matches!(t, Target::Select(Action::ClearRune))
        });
        assert_eq!(
            hud.dispatch(&mut w, 31, 31).unwrap(),
            ActionResult::RunesCleared(true)
        );
        assert!(!w.runes().is_active(28, 28));

        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Life))),
            &mut hud,
            pane,
        );
        paged(&mut hud, pane, |t| {
            matches!(t, Target::Select(Action::SpawnExotic(Recipe::AbyssLantern)))
        });
        let before = w.canonical_bytes().unwrap();
        assert!(matches!(
            hud.dispatch(&mut w, 30, 30),
            Err(WorldError::ExoticRejected(_))
        ));
        assert_eq!(before, w.canonical_bytes().unwrap());
        paged(&mut hud, pane, |t| {
            matches!(
                t,
                Target::Select(Action::SpawnExotic(Recipe::CanopySkimmer))
            )
        });
        assert!(matches!(hud.dispatch(&mut w,30,30),Ok(ActionResult::ExoticCreature(id)) if id>0));
        let mut occupied = World::new(8, Preset::BoxWorld, 32).unwrap();
        occupied.surface.set_cell(16, 16, fertile).unwrap();
        occupied.spawn(Kind::VerdantStag, 16, 16).unwrap();
        let before = occupied.canonical_bytes().unwrap();
        assert!(matches!(
            hud.dispatch(&mut occupied, 16, 16),
            Err(WorldError::ExoticRejected(
                crate::exotics::ExtraError::Occupied
            ))
        ));
        assert_eq!(occupied.canonical_bytes().unwrap(), before);
        occupied.surface.set_cell(17, 16, fertile).unwrap();
        assert!(matches!(
            hud.dispatch(&mut occupied, 17, 16),
            Ok(ActionResult::ExoticCreature(_))
        ));
        assert_eq!(occupied.bestiary().individuals().len(), 1);
        assert_eq!(occupied.exotics().unwrap().individuals().len(), 1);
    }
    #[test]
    fn paged_biome_and_gale_tools_apply_real_cells_and_native_actor_motion() {
        fn paged(hud: &mut Hud, pane: [u16; 2], test: fn(Target) -> bool) {
            for _ in 0..8 {
                if hud
                    .layout(pane)
                    .unwrap()
                    .buttons
                    .iter()
                    .any(|b| test(b.target))
                {
                    assert_eq!(hit(TargetMatching(test), hud, pane), HudHit::Consumed);
                    return;
                }
                hit(TargetMatching(|t| matches!(t, Target::Next)), hud, pane);
            }
            panic!("paged action missing");
        }
        let pane = [420, 390];
        let mut hud = Hud::default();
        let mut w = World::new(8, Preset::BoxWorld, 32).unwrap();
        let bare = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 200,
            ..EntropyCell::default()
        };
        w.surface.set_cell(16, 16, bare).unwrap();
        paged(&mut hud, pane, |t| {
            matches!(t, Target::Select(Action::Biome(Profile::SedgeMire)))
        });
        assert_eq!(
            hud.dispatch(&mut w, 16, 16).unwrap(),
            ActionResult::BiomePainted(true)
        );
        let wet_soil = w.cell(16, 16).unwrap();
        assert!(wet_soil.soil_moisture_mu > bare.soil_moisture_mu);
        assert_eq!(wet_soil.water_mu, 0);
        paged(&mut hud, pane, |t| {
            matches!(t, Target::Select(Action::Biome(Profile::Tidemark)))
        });
        let saved = w.canonical_bytes().unwrap();
        assert!(matches!(
            hud.dispatch(&mut w, 16, 16),
            Err(WorldError::BiomeRejected(
                crate::biome_brush::BiomeReject::NeedsShallows
            ))
        ));
        assert_eq!(saved, w.canonical_bytes().unwrap());

        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Weather))),
            &mut hud,
            pane,
        );
        assert_eq!(hud.gale_radius(), 3);
        hit(
            TargetMatching(|t| matches!(t, Target::Shape)),
            &mut hud,
            pane,
        );
        assert_eq!(hud.gale_radius(), 1);
        paged(&mut hud, pane, |t| {
            matches!(t, Target::Select(Action::Gale(Spin::Clockwise)))
        });
        for y in 14..=20 {
            for x in 14..=20 {
                w.surface.set_cell(x, y, bare).unwrap();
            }
        }
        let id = w.spawn(Kind::VerdantStag, 17, 16).unwrap();
        let result = hud.dispatch(&mut w, 16, 16).unwrap();
        assert!(matches!(result,ActionResult::Gale(r) if r.moved==1 && r.swept_contacts==0));
        let animal = w.bestiary().get(id).unwrap();
        assert_eq!((animal.x, animal.y), (17, 17));
    }
    #[test]
    fn directed_sea_ui_stages_one_origin_and_rejects_invalid_native_launches() {
        let pane = [420, 390];
        let mut hud = Hud::default();
        let mut w = World::new(21, Preset::BoxWorld, 32).unwrap();
        let dry = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 400,
            ..EntropyCell::default()
        };
        for x in 4..=16 {
            let c = if (7..=11).contains(&x) {
                EntropyCell {
                    material: EntropyMaterial::Sand,
                    water_mu: 640,
                    ..dry
                }
            } else {
                dry
            };
            w.surface.set_cell(x, 10, c).unwrap();
        }
        let origin = w.found(Culture::Dawnfolk, 6, 10).unwrap();
        let destination = w.found(Culture::Dawnfolk, 12, 10).unwrap();
        let saved = w.canonical_bytes().unwrap();
        assert_eq!(hud.naval_tap(&w, 6, 10), NavalTap::Inactive);
        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Towns))),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| {
                matches!(t, Target::Select(Action::Naval(VoyagePurpose::Migration)))
            }),
            &mut hud,
            pane,
        );
        assert_eq!(hud.naval_tap(&w, 31, 31), NavalTap::MissingTown);
        assert_eq!(hud.naval_origin(), None);
        assert_eq!(
            hud.dispatch(&mut w, 6, 10).unwrap(),
            ActionResult::NavalOrigin(origin)
        );
        assert_eq!(hud.naval_tap(&w, 6, 10), NavalTap::Origin(origin));
        assert_eq!(hud.naval_origin(), Some(origin));
        assert_eq!(w.canonical_bytes().unwrap(), saved);
        assert_eq!(
            hud.naval_tap(&w, 12, 10),
            NavalTap::Destination {
                purpose: VoyagePurpose::Migration,
                origin,
                destination
            }
        );
        assert_eq!(w.canonical_bytes().unwrap(), saved);
        assert!(
            matches!(
                hud.dispatch(&mut w, 12, 10),
                Err(WorldError::VoyageRejected(
                    crate::civilizations::VoyageError::Supplies
                ))
            ),
            "unsupplied origin must not launch"
        );
        assert_eq!(hud.naval_origin(), Some(origin));
        assert_eq!(w.canonical_bytes().unwrap(), saved);
        hit(
            TargetMatching(|t| matches!(t, Target::Select(Action::Naval(VoyagePurpose::Raid)))),
            &mut hud,
            pane,
        );
        assert_eq!(hud.naval_origin(), None);
        assert_eq!(
            hud.dispatch(&mut w, 6, 10).unwrap(),
            ActionResult::NavalOrigin(origin)
        );
        assert_eq!(
            hud.naval_tap(&w, 12, 10),
            NavalTap::Destination {
                purpose: VoyagePurpose::Raid,
                origin,
                destination
            }
        );
        assert!(
            matches!(
                hud.dispatch(&mut w, 12, 10),
                Err(WorldError::VoyageRejected(
                    crate::civilizations::VoyageError::NotAtWar
                ))
            ),
            "peaceful towns cannot raid"
        );
        assert_eq!(w.canonical_bytes().unwrap(), saved);
        hud.finish_naval();
        assert_eq!(hud.naval_origin(), None);
    }
    #[test]
    fn shepherd_and_chance_rune_hud_delegate_real_actor_and_terrain_work() {
        fn paged(hud: &mut Hud, pane: [u16; 2], test: fn(Target) -> bool) {
            for _ in 0..8 {
                if hud
                    .layout(pane)
                    .unwrap()
                    .buttons
                    .iter()
                    .any(|b| test(b.target))
                {
                    assert_eq!(hit(TargetMatching(test), hud, pane), HudHit::Consumed);
                    return;
                }
                hit(TargetMatching(|t| matches!(t, Target::Next)), hud, pane);
            }
            panic!("paged godcraft action missing");
        }
        let mut hud = Hud::default();
        let pane = [420, 390];
        let seed = 22;
        let mut world = World::new(seed, Preset::BoxWorld, 32).unwrap();
        let (x, y) = (4..28)
            .flat_map(|y| (4..28).map(move |x| (x, y)))
            .find(|&(x, y)| godcraft::chance_kind(seed, 0, x, y) == godcraft::ChanceKind::Drizzle)
            .unwrap();
        let dry = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 300,
            ..EntropyCell::default()
        };
        world.surface.set_cell(x.into(), y.into(), dry).unwrap();
        paged(&mut hud, pane, |t| {
            matches!(t, Target::Select(Action::RuneOfChance))
        });
        assert_eq!(
            hud.dispatch(&mut world, x, y).unwrap(),
            ActionResult::Chance(ChanceReceipt {
                kind: godcraft::ChanceKind::Drizzle,
                changed: true
            })
        );
        assert!(world.cell(x, y).unwrap().water_mu > 0);

        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Life))),
            &mut hud,
            pane,
        );
        paged(&mut hud, pane, |t| {
            matches!(t, Target::Select(Action::ShepherdPull))
        });
        let saved = world.canonical_bytes().unwrap();
        assert!(hud.dispatch(&mut world, 31, 31).is_err());
        assert_eq!(world.canonical_bytes().unwrap(), saved);
        for x in 15..=19 {
            world.surface.set_cell(x, 17, dry).unwrap();
        }
        let id = world.spawn(Kind::VerdantStag, 17, 17).unwrap();
        assert_eq!(
            hud.dispatch(&mut world, 19, 17).unwrap(),
            ActionResult::Pulled(PullReceipt {
                id,
                from: (17, 17),
                to: (18, 17)
            })
        );
        let actor = world.bestiary().get(id).unwrap();
        assert_eq!((actor.x, actor.y), (18, 17));
        assert_eq!(world.tick(), 0);
    }
    #[test]
    fn staged_divine_accords_never_mutate_until_a_valid_native_pair() {
        use crate::civilizations::{Accord, DecreeError};
        let pane = [420, 390];
        let mut hud = Hud::default();
        let mut world = World::new(21, Preset::BoxWorld, 32).unwrap();
        let dry = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 400,
            ..EntropyCell::default()
        };
        for x in [6, 14, 22] {
            world.surface.set_cell(x, 10, dry).unwrap();
        }
        let a = world.found(Culture::Dawnfolk, 6, 10).unwrap();
        let b = world.found(Culture::Stonekin, 14, 10).unwrap();
        let c = world.found(Culture::Verdant, 22, 10).unwrap();
        let before = world.canonical_bytes().unwrap();
        assert_eq!(hud.diplomacy_tap(&world, 6, 10), DiplomacyTap::Inactive);
        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Towns))),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Next)),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Select(Action::Diplomacy(Decree::Truce)))),
            &mut hud,
            pane,
        );
        assert_eq!(hud.diplomacy_tap(&world, 31, 31), DiplomacyTap::MissingTown);
        assert_eq!(
            hud.dispatch(&mut world, 6, 10).unwrap(),
            ActionResult::DiplomacyOrigin(a)
        );
        assert_eq!(hud.diplomacy_tap(&world, 6, 10), DiplomacyTap::Origin(a));
        assert_eq!(hud.diplomacy_origin(), Some(a));
        assert_eq!(
            hud.diplomacy_tap(&world, 14, 10),
            DiplomacyTap::Destination {
                decree: Decree::Truce,
                a,
                b
            }
        );
        assert_eq!(world.canonical_bytes().unwrap(), before);
        assert_eq!(
            hud.dispatch(&mut world, 14, 10).unwrap(),
            ActionResult::Decreed(Decree::Truce)
        );
        assert!(matches!(
            world.civilizations().accord(a, b),
            Some(Accord::Truce { .. })
        ));
        assert_eq!(hud.diplomacy_origin(), None);
        hit(
            TargetMatching(|t| matches!(t, Target::Select(Action::Diplomacy(Decree::Alliance)))),
            &mut hud,
            pane,
        );
        assert_eq!(
            hud.dispatch(&mut world, 6, 10).unwrap(),
            ActionResult::DiplomacyOrigin(a)
        );
        assert_eq!(
            hud.dispatch(&mut world, 22, 10).unwrap(),
            ActionResult::Decreed(Decree::Alliance)
        );
        assert_eq!(world.civilizations().accord(a, c), Some(Accord::Alliance));
        hit(
            TargetMatching(|t| matches!(t, Target::Select(Action::Diplomacy(Decree::Dissolve)))),
            &mut hud,
            pane,
        );
        assert_eq!(
            hud.dispatch(&mut world, 14, 10).unwrap(),
            ActionResult::DiplomacyOrigin(b)
        );
        let pre_reject = world.canonical_bytes().unwrap();
        assert!(matches!(
            hud.dispatch(&mut world, 22, 10),
            Err(WorldError::DecreeRejected(DecreeError::NoChange))
        ));
        assert_eq!(world.canonical_bytes().unwrap(), pre_reject);
        assert_eq!(hud.diplomacy_origin(), Some(b));
        hud.finish_diplomacy();
        assert_eq!(hud.diplomacy_origin(), None);
    }
    #[test]
    fn category_runes_real_hints_and_touch_minima_survive_both_fold_surfaces() {
        let compact = [144, 116];
        let cover = [1080, 2320];
        let inner = [2152, 2076];
        let mut hud = Hud::default();
        assert!(hud.layout(compact).unwrap().heading.is_none());
        assert!(hud.layout(cover).unwrap().heading.is_some());
        assert!(hud.layout(inner).unwrap().heading.is_some());

        for pane in [compact, cover, inner] {
            for category in Category::ALL {
                hud.category = category;
                let layout = hud.layout(pane).unwrap();
                for b in &layout.buttons {
                    let target_height = match b.target {
                        Target::Category(_) => 23,
                        Target::Prev | Target::Next | Target::Status => 20,
                        _ => 26,
                    };
                    assert!(b.rect.h >= target_height, "{pane:?} {category:?}");
                    assert!(b.rect.w >= 38, "{pane:?} {category:?}");
                }
                let mut draw = Vec::new();
                assert!(hud.build(pane, Age::Stillglass, &mut draw) < 1500);
                if pane != compact {
                    for c in Category::ALL {
                        let color = c.theme().0;
                        assert!(draw
                            .iter()
                            .any(|q| (q.tr, q.tg, q.tb, q.ta)
                                == (color[0], color[1], color[2], 0.95)));
                    }
                }
            }
        }

        hud.selected = Action::Naval(VoyagePurpose::Migration);
        assert_eq!(hud.active_heading(), "Migration / Tap origin town");
        hud.naval_origin = Some(2);
        assert_eq!(hud.active_heading(), "Migration / Tap destination town");
        hud.selected = Action::Diplomacy(Decree::Truce);
        assert_eq!(hud.active_heading(), "Truce / Tap first town");
        hud.diplomacy_origin = Some(1);
        assert_eq!(hud.active_heading(), "Truce / Tap second town");
    }
    #[test]
    fn aethermire_weather_tool_places_only_real_overlay_charge() {
        let pane = [420, 390];
        let mut hud = Hud::default();
        let mut world = World::new(21, Preset::BoxWorld, 32).unwrap();
        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Weather))),
            &mut hud,
            pane,
        );
        for _ in 0..4 {
            if hud
                .layout(pane)
                .unwrap()
                .buttons
                .iter()
                .any(|b| matches!(b.target, Target::Select(Action::Aethermire)))
            {
                break;
            }
            hit(
                TargetMatching(|t| matches!(t, Target::Next)),
                &mut hud,
                pane,
            );
        }
        hit(
            TargetMatching(|t| matches!(t, Target::Select(Action::Aethermire))),
            &mut hud,
            pane,
        );
        let before = EntropyCell {
            material: EntropyMaterial::Soil,
            ..EntropyCell::default()
        };
        world.surface.set_cell(16, 16, before).unwrap();
        assert_eq!(
            hud.dispatch(&mut world, 16, 16).unwrap(),
            ActionResult::Aethermire(72)
        );
        assert_eq!(world.cell(16, 16), Some(before));
        assert_eq!(
            world.mire().cells().collect::<Vec<_>>(),
            vec![((16, 16), 72)]
        );
        let wet = EntropyCell {
            water_mu: 400,
            ..before
        };
        world.surface.set_cell(17, 16, wet).unwrap();
        let state = world.canonical_bytes().unwrap();
        assert!(matches!(
            hud.dispatch(&mut world, 17, 16),
            Err(WorldError::MireRejected(
                crate::aethermire::MireError::UnsafeSite
            ))
        ));
        assert_eq!(world.canonical_bytes().unwrap(), state);
    }
    #[test]
    fn tide_call_uses_current_aim_size_and_force_and_moves_only_existing_water() {
        let pane = [420, 390];
        let mut hud = Hud::default();
        let mut world = World::new(21, Preset::BoxWorld, 32).unwrap();
        assert_eq!(
            hud.tide_spec(10, 10),
            TideSpec {
                x: 10,
                y: 10,
                direction: Direction::East,
                half_width: 1,
                reach: 3,
                intensity: Intensity::Steady
            }
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Weather))),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Direction)),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Shape)),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Next)),
            &mut hud,
            pane,
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Intensity)),
            &mut hud,
            pane,
        );
        assert_eq!(
            hud.tide_spec(10, 10),
            TideSpec {
                x: 10,
                y: 10,
                direction: Direction::South,
                half_width: 0,
                reach: 1,
                intensity: Intensity::Grand
            }
        );
        for _ in 0..4 {
            if hud
                .layout(pane)
                .unwrap()
                .buttons
                .iter()
                .any(|b| matches!(b.target, Target::Select(Action::TideCall)))
            {
                break;
            }
            hit(
                TargetMatching(|t| matches!(t, Target::Next)),
                &mut hud,
                pane,
            );
        }
        hit(
            TargetMatching(|t| matches!(t, Target::Select(Action::TideCall))),
            &mut hud,
            pane,
        );
        let dry = EntropyCell {
            material: EntropyMaterial::Soil,
            ..EntropyCell::default()
        };
        world
            .surface
            .set_cell(
                10,
                10,
                EntropyCell {
                    water_mu: 500,
                    pressure_head: 500,
                    ..dry
                },
            )
            .unwrap();
        world.surface.set_cell(10, 11, dry).unwrap();
        world.surface.set_cell(11, 10, dry).unwrap();
        let total = world.surface.total_h2o_mu();
        assert!(
            matches!(hud.dispatch(&mut world,10,10).unwrap(),ActionResult::Tide(r) if r.moved_mu>0 && r.changed_tiles==2)
        );
        assert_eq!(world.surface.total_h2o_mu(), total);
        assert!(world.cell(10, 11).unwrap().water_mu > 0);
        assert_eq!(world.cell(11, 10), Some(dry));
    }
    #[test]
    fn sending_settlers_creates_travelers_not_an_instant_town() {
        let pane = [420, 390];
        let mut hud = Hud::default();
        let mut world = World::new(21, Preset::BoxWorld, 32).unwrap();
        let soil = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 450,
            ..EntropyCell::default()
        };
        for y in 12..=21 {
            for x in 12..=21 {
                world.surface.set_cell(x, y, soil).unwrap();
            }
        }
        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Towns))),
            &mut hud,
            pane,
        );
        for _ in 0..4 {
            if hud.layout(pane).unwrap().buttons.iter().any(|b| {
                matches!(
                    b.target,
                    Target::Select(Action::SendSettlers(Culture::Dawnfolk))
                )
            }) {
                break;
            }
            hit(
                TargetMatching(|t| matches!(t, Target::Next)),
                &mut hud,
                pane,
            );
        }
        hit(
            TargetMatching(|t| {
                matches!(t, Target::Select(Action::SendSettlers(Culture::Dawnfolk)))
            }),
            &mut hud,
            pane,
        );
        assert_eq!(
            hud.active_heading(),
            "Send Dawnfolk / Travels before founding"
        );
        let ActionResult::Settlers(id) = hud.dispatch(&mut world, 16, 16).unwrap() else {
            panic!("missing real charter receipt");
        };
        assert!(world.civilizations().towns().is_empty());
        let party = world
            .settlers()
            .unwrap()
            .parties()
            .iter()
            .find(|p| p.id() == id)
            .unwrap();
        assert_eq!(party.path(), &[(16, 16)]);
        assert!(!party.proposed());
        world.advance().unwrap();
        assert!(world.civilizations().towns().is_empty());
        let party = world
            .settlers()
            .unwrap()
            .parties()
            .iter()
            .find(|p| p.id() == id)
            .unwrap();
        assert!(party.path().len() > 1);
    }
    #[test]
    fn moving_weather_choices_share_aim_and_clamp_size_to_native_limits() {
        let mut hud = Hud {
            category: Category::Weather,
            ..Hud::default()
        };
        assert_eq!(
            hud.skyfront_spec(1, 2, FrontKind::Rain),
            FrontSpec {
                x: 1,
                y: 2,
                direction: Direction::East,
                kind: FrontKind::Rain,
                half_width: 1,
                steps: 6,
            }
        );
        hud.direction = Direction::South;
        hud.brush = Some(Brush {
            shape: BrushShape::Ring,
            radius: 6,
            intensity: Intensity::Grand,
        });
        let spec = hud.skyfront_spec(7, 8, FrontKind::Snow);
        assert_eq!(
            (spec.x, spec.y, spec.direction, spec.kind),
            (7, 8, Direction::South, FrontKind::Snow)
        );
        assert_eq!(
            (spec.half_width, spec.steps),
            (skyfronts::MAX_HALF_WIDTH, skyfronts::MAX_STEPS)
        );
        hud.brush = Some(Brush {
            shape: BrushShape::Point,
            radius: 0,
            intensity: Intensity::Gentle,
        });
        let spec = hud.skyfront_spec(7, 8, FrontKind::Rain);
        assert_eq!((spec.half_width, spec.steps), (0, 1));
        let pane = [420, 390];
        let mut live = World::new(313, Preset::BoxWorld, 32).unwrap();
        for kind in [FrontKind::Rain, FrontKind::Snow] {
            for _ in 0..8 {
                let layout = hud.layout(pane).unwrap();
                if let Some(b) = layout
                    .buttons
                    .iter()
                    .find(|b| matches!(b.target, Target::Select(Action::Skyfront(k)) if k == kind))
                {
                    assert_eq!(
                        hud.tap(pane, b.rect.x.into(), b.rect.y.into()),
                        HudHit::Consumed
                    );
                    break;
                }
                hit(
                    TargetMatching(|t| matches!(t, Target::Next)),
                    &mut hud,
                    pane,
                );
            }
            assert_eq!(hud.selected(), Action::Skyfront(kind));
            let xy = if kind == FrontKind::Rain {
                (7, 8)
            } else {
                (10, 8)
            };
            assert!(matches!(
                hud.dispatch(&mut live, xy.0, xy.1),
                Ok(ActionResult::Skyfront(_))
            ));
        }
    }
    #[test]
    fn land_pages_reach_opt_in_starfall_scatter() {
        let pane = [420, 390];
        let mut hud = Hud {
            category: Category::Land,
            brush: Some(Brush {
                shape: BrushShape::Scatter,
                radius: 4,
                intensity: Intensity::Steady,
            }),
            ..Hud::default()
        };
        for _ in 0..10 {
            let layout = hud.layout(pane).unwrap();
            if let Some(b) = layout
                .buttons
                .iter()
                .find(|b| matches!(b.target, Target::Select(Action::StarfallScatter)))
            {
                assert_eq!(
                    hud.tap(pane, b.rect.x.into(), b.rect.y.into()),
                    HudHit::Consumed
                );
                break;
            }
            hit(
                TargetMatching(|t| matches!(t, Target::Next)),
                &mut hud,
                pane,
            );
        }
        assert_eq!(hud.selected(), Action::StarfallScatter);
        let mut world = World::new(4507, Preset::BoxWorld, 64).unwrap();
        let id = world.spawn(Kind::VerdantStag, 24, 26).unwrap();
        assert!(
            matches!(hud.dispatch(&mut world,24,26), Ok(ActionResult::StarfallScattered(r))
            if r.animals.moved==1 && r.bowl_tiles>0)
        );
        let a = world.bestiary().get(id).unwrap();
        assert_eq!((a.x, a.y), (24, 25));
    }

    #[test]
    fn weather_toolbar_casts_both_native_tornado_spins_with_aim_and_force() {
        let pane = [420, 390];
        let mut world = World::new(313, Preset::BoxWorld, 32).unwrap();
        let mut hud = Hud {
            category: Category::Weather,
            direction: Direction::South,
            brush: Some(Brush {
                shape: BrushShape::Disk,
                radius: 6,
                intensity: Intensity::Grand,
            }),
            ..Hud::default()
        };
        for (y, spin) in [(7, Spin::Clockwise), (14, Spin::CounterClockwise)] {
            let selected = Action::Tornado(spin);
            for _ in 0..8 {
                let layout = hud.layout(pane).unwrap();
                if let Some(b) = layout
                    .buttons
                    .iter()
                    .find(|b| matches!(b.target, Target::Select(a) if a == selected))
                {
                    assert_eq!(
                        hud.tap(pane, b.rect.x.into(), b.rect.y.into()),
                        HudHit::Consumed
                    );
                    break;
                }
                hit(
                    TargetMatching(|t| matches!(t, Target::Next)),
                    &mut hud,
                    pane,
                );
            }
            assert_eq!(hud.selected(), selected);
            assert!(matches!(
                hud.dispatch(&mut world, 8, y),
                Ok(ActionResult::Tornado(_))
            ));
            let storm = world.tornadoes().unwrap().active().last().unwrap();
            assert_eq!(
                (
                    storm.center,
                    storm.direction,
                    storm.spin,
                    storm.radius,
                    storm.remaining
                ),
                ((8, y), Direction::South, spin, 4, 8)
            );
        }
    }

    #[test]
    fn auto_age_button_waits_for_authoritative_confirmation() {
        let mut hud = Hud {
            category: Category::Ages,
            ..Hud::default()
        };
        let pane = [420, 390];
        for _ in 0..8 {
            let layout = hud.layout(pane).unwrap();
            if let Some(button) = layout
                .buttons
                .iter()
                .find(|b| matches!(b.target, Target::Command(HudCommand::ToggleAgeCycle)))
            {
                assert_eq!(button.text, "Auto ages Off");
                let (x, y) = (button.rect.x.into(), button.rect.y.into());
                assert_eq!(
                    hud.tap(pane, x, y),
                    HudHit::Command(HudCommand::ToggleAgeCycle)
                );
                assert!(!hud.age_cycle_enabled());
                hud.set_age_cycle_enabled(true);
                assert!(hud.age_cycle_enabled());
                let layout = hud.layout(pane).unwrap();
                assert!(layout.buttons.iter().any(|b| b.text == "Auto ages On"));
                return;
            }
            hit(
                TargetMatching(|t| matches!(t, Target::Next)),
                &mut hud,
                pane,
            );
        }
        panic!("auto ages control was unreachable");
    }
    #[test]
    fn trait_tools_display_exact_value_and_modify_only_the_touched_live_bestiary_actor() {
        let mut hud = Hud {
            category: Category::Inspect,
            ..Hud::default()
        };
        let pane = [420, 390];
        let slot = TraitSlot::PrismSheen;
        for target in [Target::TraitValue, Target::Select(Action::EditTrait(slot))] {
            for _ in 0..8 {
                let layout = hud.layout(pane).unwrap();
                if let Some(button) = layout.buttons.iter().find(|b| match (target, b.target) {
                    (Target::TraitValue, Target::TraitValue) => true,
                    (Target::Select(a), Target::Select(b)) => a == b,
                    _ => false,
                }) {
                    assert_eq!(
                        hud.tap(pane, button.rect.x.into(), button.rect.y.into()),
                        HudHit::Consumed
                    );
                    break;
                }
                hit(
                    TargetMatching(|t| matches!(t, Target::Next)),
                    &mut hud,
                    pane,
                );
            }
        }
        assert_eq!(hud.trait_value_permille(), 1000);
        assert_eq!(hud.selected(), Action::EditTrait(slot));
        assert!(hud.active_heading().contains("100%"));
        let mut w = World::new(313, Preset::BoxWorld, 32).unwrap();
        let grove = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 360,
            temp_d10: 200,
            ..EntropyCell::default()
        };
        for x in [15, 16, 17] {
            w.surface.set_cell(x, 16, grove).unwrap();
        }
        let first = w.spawn(Kind::VerdantStag, 15, 16).unwrap();
        let second = w.spawn(Kind::VerdantStag, 16, 16).unwrap();
        let plant = FieldChoice::RootedBotanical;
        w.deploy_specimen(plant.entry(), plant.stage(), 3, 17, 16)
            .unwrap();
        let untouched = w.bestiary().get(second).unwrap().organism().iridescence;
        let bytes = w.bestiary().encode();
        assert_eq!(
            hud.dispatch(&mut w, 17, 16).unwrap(),
            ActionResult::Rejected
        );
        assert_eq!(w.bestiary().encode(), bytes);
        assert_eq!(
            hud.dispatch(&mut w, 15, 16).unwrap(),
            ActionResult::TraitEdited {
                id: first,
                slot,
                value_permille: 1000,
            }
        );
        assert_eq!(w.bestiary().get(first).unwrap().organism().iridescence, 1.0);
        assert_eq!(
            w.bestiary().get(second).unwrap().organism().iridescence,
            untouched
        );
    }
    #[test]
    fn live_field_controls_require_assets_and_defer_to_native_cap() {
        use crate::field_specimens::{FieldMotion, MAX_FIELD_SPECIMENS};
        let action = Action::DeployField(FieldChoice::RootedBotanical);
        let mut hud = Hud {
            category: Category::Life,
            ..Hud::default()
        };
        let filter =
            |(target, _): &&Entry| matches!(target, Target::Select(Action::DeployField(_)));
        assert_eq!(
            entries(Category::Life, true, false)
                .iter()
                .filter(filter)
                .count(),
            0
        );
        let mut world = World::new(313, Preset::BoxWorld, 32).unwrap();
        hud.selected = action;
        assert_eq!(
            hud.dispatch(&mut world, 1, 1).unwrap(),
            ActionResult::Rejected
        );
        assert!(world.field().is_none());
        hud.set_scene_page_ready(true);
        hud.selected = Action::Inspect;
        assert_eq!(
            entries(Category::Life, true, true)
                .iter()
                .filter(filter)
                .count(),
            15
        );
        let pane = [420, 390];
        for _ in 0..8 {
            let layout = hud.layout(pane).unwrap();
            if let Some(button) = layout
                .buttons
                .iter()
                .find(|b| matches!(b.target, Target::Select(a) if a == action))
            {
                assert_eq!(
                    hud.tap(pane, button.rect.x.into(), button.rect.y.into()),
                    HudHit::Consumed
                );
                break;
            }
            hit(
                TargetMatching(|t| matches!(t, Target::Next)),
                &mut hud,
                pane,
            );
        }
        assert_eq!(hud.selected(), action);
        assert!(hud.page > 0);
        let grove = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 360,
            temp_d10: 200,
            ..EntropyCell::default()
        };
        for x in 0..=MAX_FIELD_SPECIMENS as u16 {
            world.surface.set_cell(x.into(), 1, grove).unwrap();
            let result = hud.dispatch(&mut world, x, 1);
            if x == MAX_FIELD_SPECIMENS as u16 {
                assert!(matches!(result, Err(WorldError::FieldRejected(_))));
            } else {
                assert!(matches!(result, Ok(ActionResult::FieldDeployed(_))));
            }
        }
        let field = world.field().unwrap();
        assert_eq!(field.individuals().len(), MAX_FIELD_SPECIMENS);
        assert!(field
            .individuals()
            .all(|actor| actor.motion() == FieldMotion::Rooted));
        hud.set_scene_page_ready(false);
        assert_eq!(hud.selected(), Action::Inspect);
        assert_eq!(hud.page, 0);
    }
    #[test]
    fn paused_life_awaken_pays_exact_grove_and_journals_native_stage_on_abj9() {
        use crate::bestiary::BiomeProfile::TemperateCanopy;
        use crate::field_specimens::{FieldMotion, AWAKEN_VEGETATION_COST};
        use crate::journal::{Command, Journal, Receipt};
        use crate::presentation::{Tap, WorldUi};
        use crate::view::Camera;
        use crate::Ruleset;
        let side = 32;
        let pane = [420, 390];
        let seed = 4507;
        let mut world = World::new_with_ruleset(seed, Preset::BoxWorld, side, Ruleset::V020).unwrap();
        let mut probe = World::new_with_ruleset(seed, Preset::BoxWorld, side, Ruleset::V020).unwrap();
        for _ in 0..8 { probe.advance().unwrap(); }
        let (x, y) = (2..14).flat_map(|y| (2..30).map(move |x| (x, y)))
            .find(|&(x,y)| {
                world.cell(x,y).is_some_and(|c| TemperateCanopy.admits(c))
                    && probe.cell(x,y).is_some_and(|c| {
                        c.ice_mu == 0 && c.vegetation_mu >= 180 + AWAKEN_VEGETATION_COST
                            && TemperateCanopy.admits(c)
                    })
            }).expect("real funded canopy above the Life dock");
        let mut journal = Journal::new_with_ruleset(seed, Preset::BoxWorld, side, Ruleset::V020).unwrap();
        let dormant = FieldChoice::RootedBotanical;
        let Receipt::SpecimenDeployed(id) = journal.commit(&mut world, Command::DeploySpecimen {
            x, y, entry: dormant.entry(), stage: dormant.stage(), design: dormant.design(seed, 0, x, y)
        }).unwrap() else { panic!("expected actual rooted sprout"); };
        let cam = Camera::fit(side, pane);
        let page = crate::specimen_gallery::page().unwrap();
        let mut ui = WorldUi::default();
        ui.set_scene_page_ready(true);
        let mut shadow = Hud::default();
        shadow.set_scene_page_ready(true);
        shadow.set_awakening_enabled(true);
        let tap_where = |shadow: &mut Hud, predicate: fn(Target) -> bool| {
            let layout = shadow.layout(pane).unwrap();
            let b = layout.buttons.iter().find(|b| predicate(b.target)).unwrap();
            let at = [f32::from(b.rect.x), f32::from(b.rect.y)];
            assert_eq!(shadow.tap(pane, at[0], at[1]), HudHit::Consumed);
            at
        };
        let at = tap_where(&mut shadow, |t| matches!(t, Target::Category(Category::Life)));
        assert_eq!(ui.tap(&mut world, &mut journal, cam, pane, at).unwrap(), Tap::Consumed);
        // Navigate through actual controls, even if later builds append
        // other Life tools before this one.
        for _ in 0..10 {
            if shadow.layout(pane).unwrap().buttons.iter().any(|b| {
                matches!(b.target, Target::Select(Action::AwakenGrove))
            }) { break; }
            let next = tap_where(&mut shadow, |t| matches!(t, Target::Next));
            assert_eq!(ui.tap(&mut world, &mut journal, cam, pane, next).unwrap(), Tap::Consumed);
        }
        let at = tap_where(&mut shadow, |t| matches!(t, Target::Select(Action::AwakenGrove)));
        assert_eq!(ui.tap(&mut world, &mut journal, cam, pane, at).unwrap(), Tap::Consumed);
        let [ox,oy] = cam.origin(pane);
        let target = [ox+(f32::from(x)+0.5)*cam.pitch(),oy+(f32::from(y)+0.5)*cam.pitch()];
        let empty = journal.encode();
        assert_eq!(&empty[..4], b"ABJ8");
        assert_eq!(ui.tap(&mut world,&mut journal,cam,pane,target).unwrap(), Tap::Consumed);
        assert!(ui.last_outcome().is_some_and(|o| !o.accepted && o.summary.contains("8 ticks")));
        assert_eq!(journal.encode(), empty);
        for _ in 0..8 { journal.advance(&mut world).unwrap(); }
        let before = world.cell(x,y).unwrap();
        let unchanged = world.canonical_bytes().unwrap();
        let abj8 = journal.encode();
        ui.set_paused(false);
        assert_eq!(ui.tap(&mut world,&mut journal,cam,pane,target).unwrap(), Tap::Consumed);
        assert_eq!(journal.encode(), abj8);
        assert_eq!(world.canonical_bytes().unwrap(), unchanged);
        ui.set_paused(true);
        assert_eq!(ui.tap(&mut world,&mut journal,cam,pane,target).unwrap(), Tap::Action(
            Receipt::GroveAwakened{id, vegetation_spent: AWAKEN_VEGETATION_COST}
        ));
        let grown = world.field().unwrap().get(id).unwrap();
        assert_eq!((grown.tile(), grown.age_ticks(), grown.motion()), ((x,y), 8, FieldMotion::Ground));
        assert_eq!(world.cell(x,y).unwrap().vegetation_mu, before.vegetation_mu - AWAKEN_VEGETATION_COST);
        let bytes = journal.encode();
        assert_eq!(&bytes[..4],b"ABJ9");
        assert_eq!(ui.tap(&mut world,&mut journal,cam,pane,target).unwrap(), Tap::Consumed);
        assert_eq!(journal.encode(), bytes);
        let (cold_journal, mut cold) = Journal::reopen(&bytes).unwrap();
        assert_eq!(cold_journal.encode(),bytes);
        assert_eq!(cold.canonical_bytes().unwrap(),world.canonical_bytes().unwrap());
        let render = |w: &World| {
            let mut q = Vec::new();
            assert_eq!(crate::specimen_gallery::append_field(w, page, cam, pane, 1.0, &mut q),1);
            q
        };
        assert_eq!(render(&world),render(&cold));
        world.advance().unwrap();
        cold.advance().unwrap();
        assert_eq!(cold.canonical_bytes().unwrap(),world.canonical_bytes().unwrap());
    }

    #[test]
    fn life_menu_reaches_two_genuine_botanical_stages_and_walks_only_the_mature_actor() {
        use crate::field_specimens::FieldMotion;
        use crate::journal::{Journal, Receipt};
        use crate::presentation::{Tap, WorldUi};
        use crate::view::Camera;
        const PANE: [u16; 2] = [420, 390];
        let mut world = World::new(4507, Preset::BoxWorld, 32).unwrap();
        let mut journal = Journal::new(4507, Preset::BoxWorld, 32).unwrap();
        let page = crate::specimen_gallery::page().unwrap();
        let camera = Camera::fit(32, PANE);
        let mut ui = WorldUi::default();
        ui.set_scene_page_ready(true);
        let mut layout = Hud::default();
        layout.set_scene_page_ready(true);
        fn same_target(a: Target, b: Target) -> bool {
            match (a, b) {
                (Target::Category(x), Target::Category(y)) => x == y,
                (Target::Select(x), Target::Select(y)) => x == y,
                (Target::Next, Target::Next) => true,
                _ => false,
            }
        }

        fn pick(
            target: Target,
            hud: &mut Hud,
            ui: &mut WorldUi,
            world: &mut World,
            journal: &mut Journal,
            camera: Camera,
        ) {
            let pane = hud.layout(PANE).unwrap();
            let b = pane
                .buttons
                .iter()
                .find(|b| same_target(b.target, target))
                .unwrap();
            let point = [f32::from(b.rect.x), f32::from(b.rect.y)];
            assert_eq!(hud.tap(PANE, point[0], point[1]), HudHit::Consumed);
            assert_eq!(
                ui.tap(world, journal, camera, PANE, point).unwrap(),
                Tap::Consumed
            );
        }
        let mut ids = Vec::new();
        for (choice, (x, y)) in [
            (FieldChoice::RootedBotanical, (12u16, 4u16)),
            (FieldChoice::WalkingGrove, (17u16, 4u16)),
        ] {
            // Weather -> Life resets the page between the two real picks.
            for category in [Category::Weather, Category::Life] {
                pick(
                    Target::Category(category),
                    &mut layout,
                    &mut ui,
                    &mut world,
                    &mut journal,
                    camera,
                );
            }
            let target = Target::Select(Action::DeployField(choice));
            for _ in 0..10 {
                if layout
                    .layout(PANE)
                    .unwrap()
                    .buttons
                    .iter()
                    .any(|b| same_target(b.target, target))
                {
                    break;
                }
                pick(
                    Target::Next,
                    &mut layout,
                    &mut ui,
                    &mut world,
                    &mut journal,
                    camera,
                );
            }
            pick(
                target,
                &mut layout,
                &mut ui,
                &mut world,
                &mut journal,
                camera,
            );
            let [ox, oy] = camera.origin(PANE);
            let point = [
                ox + (f32::from(x) + 0.5) * camera.pitch(),
                oy + (f32::from(y) + 0.5) * camera.pitch(),
            ];
            let Tap::Action(Receipt::SpecimenDeployed(id)) = ui
                .tap(&mut world, &mut journal, camera, PANE, point)
                .unwrap()
            else {
                panic!("native botanical placement should be journaled");
            };
            let actor = world.field().unwrap().get(id).unwrap();
            assert_eq!(actor.entry(), choice.entry());
            assert_eq!(actor.organism().blueprint.stage, choice.stage());
            ids.push(id);
        }
        let [rooted, walking] = [ids[0], ids[1]];
        let mut advanced = false;
        for _ in 0..8 {
            journal.advance(&mut world).unwrap();
            let field = world.field().unwrap();
            let r = field.get(rooted).unwrap();
            let w = field.get(walking).unwrap();
            assert_eq!((r.tile(), r.motion()), ((12, 4), FieldMotion::Rooted));
            assert_eq!(w.motion(), FieldMotion::Ground);
            advanced |= w.moved_last();
        }
        assert!(advanced);
        let (_, restored) = Journal::reopen(&journal.encode()).unwrap();
        assert_eq!(
            restored.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
        let render = |w: &World| {
            let mut frame = Vec::new();
            assert_eq!(
                crate::specimen_gallery::append_field(w, page, camera, PANE, 0.5, &mut frame),
                2
            );
            frame
        };
        let warm = render(&world);
        assert_eq!(warm, render(&restored));
        assert_ne!([warm[0].u0, warm[0].v0], [warm[1].u0, warm[1].v0]);
    }

    #[test]
    fn new_field_species_are_reachable_and_deploy_only_in_their_real_habitats() {
        let pane = [420, 390];
        let grove = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 360,
            temp_d10: 200,
            ..EntropyCell::default()
        };
        let cases = [
            (
                FieldChoice::FungalHexapod,
                EntropyCell {
                    soil_moisture_mu: 620,
                    ..grove
                },
            ),
            (
                FieldChoice::CrystalCarapace,
                EntropyCell {
                    material: EntropyMaterial::Stone,
                    ..grove
                },
            ),
            (
                FieldChoice::VolcanicSerpent,
                EntropyCell {
                    material: EntropyMaterial::Stone,
                    temp_d10: 340,
                    ..grove
                },
            ),
            (FieldChoice::CanopyShellback, grove),
        ];
        for (choice, habitat) in cases {
            let mut hud = Hud {
                category: Category::Life,
                ..Hud::default()
            };
            hud.set_scene_page_ready(true);
            let action = Action::DeployField(choice);
            let mut tapped = false;
            for _ in 0..10 {
                let layout = hud.layout(pane).unwrap();
                if let Some(b) = layout
                    .buttons
                    .iter()
                    .find(|b| matches!(b.target, Target::Select(a) if a == action))
                {
                    assert_eq!(
                        hud.tap(pane, b.rect.x.into(), b.rect.y.into()),
                        HudHit::Consumed
                    );
                    tapped = true;
                    break;
                }
                hit(
                    TargetMatching(|t| matches!(t, Target::Next)),
                    &mut hud,
                    pane,
                );
            }
            assert!(tapped);
            assert_eq!(hud.selected(), action);
            let mut world = World::new(313, Preset::BoxWorld, 32).unwrap();
            let rejected = if choice == FieldChoice::CanopyShellback {
                EntropyCell {
                    vegetation_mu: 179,
                    ..grove
                }
            } else {
                grove
            };
            world.surface.set_cell(15, 16, rejected).unwrap();
            world.surface.set_cell(16, 16, habitat).unwrap();
            assert!(matches!(
                hud.dispatch(&mut world, 15, 16),
                Err(WorldError::FieldRejected(_))
            ));
            assert!(matches!(
                hud.dispatch(&mut world, 16, 16),
                Ok(ActionResult::FieldDeployed(_))
            ));
            let field = world.field().unwrap();
            let actor = field.individuals().next().unwrap();
            assert_eq!(actor.entry(), choice.entry());
            assert_eq!(actor.tile(), (16, 16));
            assert_eq!(field.individuals().count(), 1);
        }
    }

    #[test]
    fn missing_kingdoms_have_real_player_painted_habitats_and_cold_fields() {
        use crate::biome_brush::Profile;
        use crate::journal::{Command, Journal, Receipt};
        let pane = [420, 390];
        let mut world = World::new(4507, Preset::BoxWorld, 32).unwrap();
        let mut journal = Journal::new(4507, Preset::BoxWorld, 32).unwrap();
        let mut hud = Hud {
            category: Category::Life,
            ..Hud::default()
        };
        hud.set_scene_page_ready(true);
        let mut placements = Vec::new();
        for (choice, profile, x) in [
            (FieldChoice::GladeMite, Profile::WhisperGlade, 11),
            (FieldChoice::UmbralWalker, Profile::UmbralShelf, 16),
            (FieldChoice::UmbralJelly, Profile::UmbralShelf, 21),
        ] {
            for xx in [x, x + 1] {
                journal
                    .commit(
                        &mut world,
                        Command::Terrain {
                            x: xx,
                            y: 16,
                            tool: Tool::Paint(EntropyMaterial::Soil),
                        },
                    )
                    .unwrap();
            }
            let action = Action::DeployField(choice);
            hud.page = 0;
            for _ in 0..10 {
                let layout = hud.layout(pane).unwrap();
                if let Some(b) = layout
                    .buttons
                    .iter()
                    .find(|b| matches!(b.target, Target::Select(a) if a == action))
                {
                    assert_eq!(
                        hud.tap(pane, b.rect.x.into(), b.rect.y.into()),
                        HudHit::Consumed
                    );
                    break;
                }
                hit(
                    TargetMatching(|t| matches!(t, Target::Next)),
                    &mut hud,
                    pane,
                );
            }
            assert_eq!(hud.selected(), action);
            let make_spawn = |xx| Command::DeploySpecimen {
                entry: choice.entry(),
                stage: choice.stage(),
                design: choice.design(4507, 0, xx, 16),
                x: xx,
                y: 16,
            };
            let before = journal.encode();
            assert!(journal.commit(&mut world, make_spawn(x + 1)).is_err());
            assert_eq!(journal.encode(), before);
            assert!(matches!(
                journal.commit(&mut world, Command::Biome { x, y: 16, profile }),
                Ok(Receipt::Biome(true))
            ));
            journal.commit(&mut world, make_spawn(x)).unwrap();
            placements.push((choice.entry(), (x, 16)));
        }
        let live: Vec<_> = world
            .field()
            .unwrap()
            .individuals()
            .map(|a| (a.entry(), a.tile()))
            .collect();
        assert_eq!(live, placements);
        let (_, cold) = Journal::reopen(&journal.encode()).unwrap();
        assert_eq!(
            world.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
    }

    #[test]
    fn town_menu_uplifts_only_a_ready_native_founder_on_its_current_tile() {
        let pane = [420, 390];
        let mut hud = Hud {
            category: Category::Towns,
            ..Hud::default()
        };
        for _ in 0..8 {
            let layout = hud.layout(pane).unwrap();
            if let Some(b) = layout
                .buttons
                .iter()
                .find(|b| matches!(b.target, Target::Select(Action::Uplift)))
            {
                assert_eq!(
                    hud.tap(pane, b.rect.x.into(), b.rect.y.into()),
                    HudHit::Consumed
                );
                break;
            }
            hit(
                TargetMatching(|t| matches!(t, Target::Next)),
                &mut hud,
                pane,
            );
        }
        assert_eq!(hud.selected(), Action::Uplift);
        assert!(hud.active_heading().contains("adult Lantern Mycelith"));
        let mut world = World::new(501, Preset::BoxWorld, 32).unwrap();
        let land = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 420,
            soil_moisture_mu: 700,
            ..Default::default()
        };
        world.surface.set_cell(5, 5, land).unwrap();
        let id = world.spawn(Kind::LanternMycelith, 5, 5).unwrap();
        assert_eq!(
            hud.dispatch(&mut world, 5, 5).unwrap(),
            ActionResult::Rejected
        );
        let temp_d10 = (world
            .bestiary()
            .get(id)
            .unwrap()
            .organism()
            .thermal_optimum_c
            * 10.0)
            .round() as i16;
        for y in 0..32 {
            for x in 0..32 {
                world
                    .surface
                    .set_cell(x, y, EntropyCell { temp_d10, ..land })
                    .unwrap();
            }
        }
        for _ in 0..24 {
            world.advance().unwrap();
        }
        let actor = world.bestiary().get(id).unwrap();
        let (x, y) = (actor.x, actor.y);
        assert_eq!(uplift_target(&world, x, y), Some(id));
        assert_eq!(
            hud.dispatch(&mut world, (x + 1) % 32, y).unwrap(),
            ActionResult::Rejected
        );
        let registry = world.bestiary().encode();
        assert!(matches!(
            hud.dispatch(&mut world, x, y).unwrap(),
            ActionResult::Chartered(_)
        ));
        assert_eq!(world.civilizations().towns()[0].culture, Culture::Mycelial);
        assert_eq!(world.bestiary().encode(), registry);
        let state = world.canonical_bytes().unwrap();
        assert!(matches!(
            hud.dispatch(&mut world, x, y),
            Err(WorldError::CharterRejected)
        ));
        assert_eq!(world.canonical_bytes().unwrap(), state);
    }

    #[test]
    fn town_farm_controls_pick_real_ownership_and_exact_plot() {
        use crate::crop_plots::{CropError, CropEvent};
        fn paged(hud: &mut Hud, pane: [u16; 2], action: Action) {
            for _ in 0..5 {
                let layout = hud.layout(pane).unwrap();
                if let Some(b) = layout
                    .buttons
                    .iter()
                    .find(|b| matches!(b.target,Target::Select(a) if a==action))
                {
                    assert_eq!(
                        hud.tap(pane, b.rect.x.into(), b.rect.y.into()),
                        HudHit::Consumed
                    );
                    return;
                }
                hit(TargetMatching(|t| matches!(t, Target::Next)), hud, pane);
            }
            panic!("town command missing");
        }
        let pane = [420, 390];
        let mut hud = Hud::default();
        let mut w = World::new(21, Preset::BoxWorld, 32).unwrap();
        let soil = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 500,
            soil_moisture_mu: 550,
            ..EntropyCell::default()
        };
        for y in 12..=22 {
            for x in 12..=22 {
                w.surface.set_cell(x, y, soil).unwrap();
            }
        }
        let town = w.found(Culture::Dawnfolk, 16, 16).unwrap();
        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Towns))),
            &mut hud,
            pane,
        );
        paged(&mut hud, pane, Action::Fortify);
        assert_eq!(town_target(&w, 16, 16), Some(town));
        assert_eq!(crop_town_target(&w, 17, 16), Some(town));
        let old = w.canonical_bytes().unwrap();
        assert_eq!(
            hud.dispatch(&mut w, 31, 31).unwrap(),
            ActionResult::Rejected
        );
        assert!(matches!(
            hud.dispatch(&mut w, 16, 16),
            Err(WorldError::FortRejected(
                crate::civilizations::FortError::InsufficientSupplies
            ))
        ));
        assert_eq!(w.canonical_bytes().unwrap(), old);

        paged(&mut hud, pane, Action::PlantCrop);
        assert_eq!(
            hud.dispatch(&mut w, 31, 31).unwrap(),
            ActionResult::Rejected
        );
        let ActionResult::CropPlanted(id) = hud.dispatch(&mut w, 17, 16).unwrap() else {
            panic!("missing planted plot");
        };
        assert_eq!(crop_target(&w, 17, 16), Some(id));
        assert_eq!(crop_target(&w, 18, 16), None);
        paged(&mut hud, pane, Action::HarvestCrop);
        assert_eq!(
            hud.dispatch(&mut w, 18, 16).unwrap(),
            ActionResult::Rejected
        );
        assert!(matches!(
            hud.dispatch(&mut w, 17, 16),
            Err(WorldError::CropRejected(CropError::NotReady))
        ));
        for _ in 0..16 {
            if w.crops()
                .unwrap()
                .plots()
                .iter()
                .any(|p| p.id() == id && p.is_mature())
            {
                break;
            }
            w.advance().unwrap();
        }
        let ActionResult::CropHarvested(receipt) = hud.dispatch(&mut w, 17, 16).unwrap() else {
            panic!("missing actual harvest");
        };
        assert_eq!(
            (receipt.id, receipt.town, receipt.event),
            (id, town, CropEvent::Harvested)
        );
        assert!(receipt.food > 0);
        assert_eq!(crop_target(&w, 17, 16), None);
    }
    #[test]
    fn town_bridge_tools_stage_exact_span_then_retry_without_early_debit() {
        let pane = [702, 438];
        let mut w = World::new(4507, crate::Preset::BoxWorld, 64).unwrap();
        let origin = w.found(Culture::Dawnfolk, 27, 30).unwrap();
        let destination = w.found(Culture::Dawnfolk, 35, 30).unwrap();
        let wet = (30, 30);
        let tick = w.tick();
        w.apply(Input {
            tick,
            x: wet.0,
            y: wet.1,
            tool: Tool::Rain,
        })
        .unwrap();
        powers::apply_shaped(
            &mut w,
            PowerInput {
                tick,
                x: wet.0,
                y: wet.1,
                power: Power::Dryspell,
                direction: Direction::East,
            },
            BrushShape::Point,
            0,
            Intensity::Steady,
        )
        .unwrap();

        let mut hud = Hud {
            category: Category::Towns,
            selected: Action::BuildFootbridge(BridgeAxis::EastWest),
            ..Default::default()
        };
        let listed = entries(Category::Towns, true, false);
        // Pin the bridge and Farmhand slots. Later additions must not push
        // these controls to a different page on compact screens.
        let tail = &listed[20..25];
        assert!(matches!(
            tail[0].0,
            Target::Select(Action::BuildFootbridge(BridgeAxis::EastWest))
        ));
        assert!(matches!(
            tail[1].0,
            Target::Select(Action::BuildFootbridge(BridgeAxis::NorthSouth))
        ));
        assert!(matches!(tail[2].0, Target::Select(Action::BridgeCaravan)));
        assert!(matches!(tail[3].0, Target::Select(Action::AssignFarmhand)));
        assert!(matches!(tail[4].0, Target::Select(Action::ClearFarmhand)));
        let initial_wood = w.civilizations().towns()[0].wood;
        assert_eq!(
            hud.footbridge_spec(&w, wet.0, wet.1),
            Some(BridgeSpec {
                town: origin,
                wet,
                axis: BridgeAxis::EastWest
            })
        );
        let ActionResult::FootbridgeBuilt(bridge) = hud.dispatch(&mut w, wet.0, wet.1).unwrap()
        else {
            panic!("bridge absent")
        };
        assert_eq!(
            w.civilizations().towns()[0].wood,
            initial_wood - crate::FOOTBRIDGE_WOOD
        );
        hud.selected = Action::BridgeCaravan;
        let baseline = w.canonical_bytes().unwrap();
        assert_eq!(
            hud.bridge_caravan_tap(&w, 27, 30),
            BridgeCaravanTap::MissingBridge
        );
        assert_eq!(
            hud.dispatch(&mut w, wet.0, wet.1).unwrap(),
            ActionResult::BridgeSelected(bridge)
        );
        assert_eq!(
            hud.dispatch(&mut w, 27, 30).unwrap(),
            ActionResult::BridgeCaravanOrigin(origin)
        );
        assert_eq!(w.canonical_bytes().unwrap(), baseline);
        assert!(hud.dispatch(&mut w, 35, 30).is_err());
        assert_eq!(hud.bridge_caravan_bridge(), Some(bridge));
        assert_eq!(hud.bridge_caravan_origin(), Some(origin));
        assert_eq!(w.canonical_bytes().unwrap(), baseline);
        w.decree(origin, destination, Decree::Alliance).unwrap();
        assert!(matches!(
            hud.dispatch(&mut w, 35, 30).unwrap(),
            ActionResult::BridgeCaravanLaunched(_)
        ));
        assert_eq!(
            (hud.bridge_caravan_bridge(), hud.bridge_caravan_origin()),
            (None, None)
        );

        assert_eq!(
            hud.bridge_caravan_tap(&w, wet.0, wet.1),
            BridgeCaravanTap::Bridge(bridge)
        );
        assert_eq!(
            hud.bridge_caravan_tap(&w, 27, 30),
            BridgeCaravanTap::Origin(origin)
        );
        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Land))),
            &mut hud,
            pane,
        );
        assert_eq!(
            (hud.bridge_caravan_bridge(), hud.bridge_caravan_origin()),
            (None, None)
        );
    }

    #[test]
    fn land_caravan_menu_keeps_failed_staged_origin_and_recalls_actual_outbound_tile() {
        fn choose(hud: &mut Hud, pane: [u16; 2], wanted: Action) {
            for _ in 0..12 {
                let layout = hud.layout(pane).unwrap();
                if let Some(button) = layout
                    .buttons
                    .iter()
                    .find(|b| matches!(b.target, Target::Select(action) if action==wanted))
                {
                    assert_eq!(
                        hud.tap(pane, button.rect.x.into(), button.rect.y.into()),
                        HudHit::Consumed
                    );
                    return;
                }
                assert_eq!(
                    hit(TargetMatching(|t| matches!(t, Target::Next)), hud, pane),
                    HudHit::Consumed
                );
            }
            panic!("missing caravan menu action {wanted:?}");
        }

        let pane = [702, 438];
        let mut w = World::new(4507, crate::Preset::BoxWorld, 64).unwrap();
        let one = w.found(Culture::Dawnfolk, 27, 30).unwrap();
        let two = w.found(Culture::Dawnfolk, 35, 30).unwrap();
        let mut hud = Hud::default();
        hit(
            TargetMatching(|t| matches!(t, Target::Category(Category::Towns))),
            &mut hud,
            pane,
        );
        choose(&mut hud, pane, Action::Caravan);
        let before = w.canonical_bytes().unwrap();
        assert_eq!(
            hud.dispatch(&mut w, 27, 30).unwrap(),
            ActionResult::CaravanOrigin(one)
        );
        assert!(hud.dispatch(&mut w, 35, 30).is_err());
        assert_eq!(hud.naval_origin(), Some(one));
        assert_eq!(w.canonical_bytes().unwrap(), before);
        w.decree(one, two, Decree::Alliance).unwrap();
        let id = match hud.dispatch(&mut w, 35, 30).unwrap() {
            ActionResult::CaravanLaunched(id) => id,
            other => panic!("expected physical caravan, got {other:?}"),
        };
        w.advance().unwrap();
        let (x, y) = w.civilizations().caravans()[0].position;
        choose(&mut hud, pane, Action::RecallCaravan);
        assert_eq!(
            hud.dispatch(&mut w, x, y).unwrap(),
            ActionResult::CaravanRecalled(id)
        );
    }
}

#[cfg(test)]
mod living_bestiary_normal_world_tests {
    use super::*;
    use crate::{
        journal::{Journal, Receipt},
        presentation::{Tap, WorldUi},
        studio::{StudioAtlas, StudioFrame},
        view::Camera,
        Preset, Ruleset,
    };

    #[allow(clippy::too_many_arguments)]
    fn select(
        ui: &mut WorldUi,
        shadow: &mut Hud,
        world: &mut World,
        journal: &mut Journal,
        camera: Camera,
        pane: [u16; 2],
        category: Category,
        action: Action,
    ) {
        let at = shadow.category_center(pane, category).unwrap();
        assert_eq!(shadow.tap(pane, at[0], at[1]), HudHit::Consumed);
        assert_eq!(
            ui.tap(world, journal, camera, pane, at).unwrap(),
            Tap::Consumed
        );
        for _ in 0..24 {
            let hit = shadow.action_center(pane, action);
            let at = hit.unwrap_or_else(|| shadow.next_page_center(pane).unwrap());
            assert_eq!(shadow.tap(pane, at[0], at[1]), HudHit::Consumed);
            assert_eq!(
                ui.tap(world, journal, camera, pane, at).unwrap(),
                Tap::Consumed
            );
            if hit.is_some() {
                return;
            }
        }
        panic!("missing ordinary {category:?} control: {action:?}");
    }

    #[test]
    fn dominion_town_drawer_founds_and_dispatches_goblins_by_touch() {
        for pane in [[420, 390], [1076, 768]] {
            for action in [Action::Found(Culture::Rivetkin), Action::SendSettlers(Culture::Rivetkin)] {
                let mut w = World::new_dominion(9181, Preset::Watershed, 64, true, true).unwrap();
                let mut j = Journal::new_dominion(9181, Preset::Watershed, 64, true, true).unwrap();
                let mut ui = WorldUi::default();
                let mut shadow = Hud::default();
                shadow.set_goblin_charters(true);
                let camera = Camera::fit(64, pane);
                select(&mut ui, &mut shadow, &mut w, &mut j, camera, pane, Category::Towns, action);
                let [x, y] = camera.origin(pane);
                let point = [x + 31.5 * camera.pitch(), y + 33.5 * camera.pitch()];
                assert!(!shadow.captures_point(pane, point));
                let result = ui.tap(&mut w, &mut j, camera, pane, point).unwrap();
                assert!(matches!((action, result),
                    (Action::Found(_), Tap::Action(Receipt::Found(1))) |
                    (Action::SendSettlers(_), Tap::Action(Receipt::Settlers(_)))));
                let text = ui.last_outcome().unwrap();
                assert!(text.accepted);
                if matches!(action, Action::Found(_)) {
                    assert_eq!(text.summary, "Rivetkin goblins founded Brasswash");
                } else {
                    assert_eq!(text.summary, "Rivetkin goblins set out near the center");
                    assert!(w.civilizations().towns().is_empty());
                }
                for _ in 0..8 {
                    j.advance(&mut w).unwrap();
                }
                assert_eq!(w.town_lineage(1), Some(crate::lineage::Lineage::Goblin));
                shadow.set_goblin_charters(false);
                assert_eq!(shadow.selected(), Action::Inspect);
                assert!(!shadow.visible_entries().into_iter().any(|(target, _)|
                    matches!(target, Target::Select(a) if a == action)));
            }
        }
    }

    #[test]
    fn compact_dock_and_zoomed_corners_keep_their_own_hit_regions() {
        let (seed, side, preset) = (9181, 64, Preset::ShatteredSeas);
        let atlas = StudioAtlas::bake(seed).unwrap();
        let mut world = World::new_dominion(seed, preset, side, false, true).unwrap();
        let mut journal = Journal::new_dominion(seed, preset, side, false, true).unwrap();
        let before = (world.canonical_bytes().unwrap(), journal.encode());
        let mut hud = Hud::default();
        hud.set_dock_expanded(false);
        for pane in [[420, 820], [1024, 1000]] {
            let dock = hud.backing_bounds(pane).unwrap();
            let center = pane.map(|v| f32::from(v) * 0.5);
            let button = hud.category_center(pane, Category::Life).unwrap();
            for corner in [[0, 0], [0, side - 1], [side - 1, 0], [side - 1, side - 1]] {
                let mut ui = WorldUi::compact();
                let mut camera = Camera::explore(side, pane);
                camera.zoom_at(side, pane, center, 1_000.);
                camera.pan(side, pane, corner.map(|c| if c == 0 { 1e6 } else { -1e6 }));
                assert_eq!(camera.hit(side, pane, center), Some(corner));
                // The actual map corners can sit in the middle of a free-edge
                // viewport. Empty margins must never select the nearest tile.
                let margin = [
                    if corner[0] == 0 {
                        1.
                    } else {
                        f32::from(pane[0]) - 1.
                    },
                    center[1],
                ];
                assert_eq!(camera.hit(side, pane, margin), None);
                assert_eq!(
                    ui.tap(&mut world, &mut journal, camera, pane, margin)
                        .unwrap(),
                    Tap::Outside
                );
                assert_eq!(
                    ui.dock_bounds(pane),
                    std::array::from_fn(|i| f32::from(dock[i]) / f32::from(pane[i % 2]))
                );
                let packet = ui.frame_at_progress(&world, &atlas, camera, pane, 1.);
                let [r, g, b] = Category::Life.theme().0;
                assert!(packet.iter().any(|q| {
                    [q.tr, q.tg, q.tb, q.ta] == [r, g, b, 0.95]
                        && q.x0 <= button[0]
                        && button[0] < q.x1
                        && q.y0 >= f32::from(dock[1])
                        && q.y1 <= f32::from(dock[3])
                }));
                assert_eq!(
                    ui.tap(&mut world, &mut journal, camera, pane, button)
                        .unwrap(),
                    Tap::Consumed
                );
                assert!(ui.dock_bounds(pane)[1] < f32::from(dock[1]) / f32::from(pane[1]));
            }
        }
        assert_eq!((world.canonical_bytes().unwrap(), journal.encode()), before);
    }

    #[test]
    fn normal_life_buttons_reach_live_poses_and_v020_saves_reopen_without_art_mutations() {
        let pane = [420, 390];
        let (seed, side, preset) = (9181, 64, Preset::Continents);
        let atlas = StudioAtlas::bake(seed).unwrap();
        atlas.validate().unwrap();
        for action in [
            Action::Spawn(Kind::VerdantStag),
            Action::Spawn(Kind::AbyssShoal),
            Action::Spawn(Kind::CrystalGrazer),
            Action::SpawnExotic(Recipe::CinderShell),
        ] {
            // An ordinary New World, not the special sanctuary helper or a
            // synthetic environment. Volcanic Cinder Shell requires a warm
            // rocky shelf, which the normal Cinderwash landscape tool makes.
            let mut w = World::new_with_ruleset(seed, preset, side, Ruleset::V020).unwrap();
            let mut j = Journal::new_with_ruleset(seed, preset, side, Ruleset::V020).unwrap();
            let cells = || (2..30).flat_map(|y| (2..62).map(move |x| (x, y)));
            let rocky_profile = match action {
                Action::Spawn(Kind::CrystalGrazer) => Some(Profile::ShaleStep),
                Action::SpawnExotic(Recipe::CinderShell) => Some(Profile::Cinderwash),
                _ => None,
            };
            let admits = |c| match action {
                Action::Spawn(kind) => kind.suitable(c),
                Action::SpawnExotic(recipe) => recipe.admits(c),
                _ => unreachable!(),
            };
            let target = cells()
                .find(|&(x, y)| {
                    w.cell(x, y).is_some_and(|old| match rocky_profile {
                        Some(profile) => {
                            !admits(old)
                                && crate::biome_brush::transform(profile, old)
                                    .is_ok_and(|r| r.changed && admits(r.after))
                        }
                        None => admits(old),
                    })
                })
                .unwrap_or_else(|| panic!("normal seed lacks a fixture for {action:?}"));
            let camera = Camera::fit(side, pane);
            let mut ui = WorldUi::default();
            let mut shadow = Hud::default();
            shadow.set_awakening_enabled(true);
            select(
                &mut ui,
                &mut shadow,
                &mut w,
                &mut j,
                camera,
                pane,
                Category::Life,
                action,
            );
            let [ox, oy] = camera.origin(pane);
            let pitch = camera.pitch();
            let point = [
                ox + (f32::from(target.0) + 0.5) * pitch,
                oy + (f32::from(target.1) + 0.5) * pitch,
            ];
            assert!(!shadow.captures_point(pane, point));
            if matches!(action, Action::SpawnExotic(Recipe::CinderShell)) {
                let before = j.encode();
                let state = w.canonical_bytes().unwrap();
                assert!(matches!(
                    ui.tap(&mut w, &mut j, camera, pane, point),
                    Err(crate::journal::JournalError::World(
                        WorldError::ExoticRejected(crate::exotics::ExtraError::Unsuitable)
                    ))
                ));
                assert!(ui
                    .last_outcome()
                    .is_some_and(|o| { !o.accepted && o.summary.contains("Try Cinderwash") }));
                assert_eq!(j.encode(), before);
                assert_eq!(w.canonical_bytes().unwrap(), state);
            }
            if let Some(profile) = rocky_profile {
                select(
                    &mut ui,
                    &mut shadow,
                    &mut w,
                    &mut j,
                    camera,
                    pane,
                    Category::Land,
                    Action::Biome(profile),
                );
                assert_eq!(
                    ui.tap(&mut w, &mut j, camera, pane, point).unwrap(),
                    Tap::Action(Receipt::Biome(true))
                );
                assert!(admits(w.cell(target.0, target.1).unwrap()));
                select(
                    &mut ui,
                    &mut shadow,
                    &mut w,
                    &mut j,
                    camera,
                    pane,
                    Category::Life,
                    action,
                );
            }
            let receipt = ui.tap(&mut w, &mut j, camera, pane, point).unwrap();
            let frame = match (action, receipt) {
                (Action::Spawn(kind), Tap::Action(Receipt::Spawn(id))) => {
                    let a = w.bestiary().get(id).unwrap();
                    assert_eq!(a.kind, kind);
                    StudioFrame::living_bestiary(kind, a.organism().blueprint.stage)
                        .unwrap()
                        .idle_a
                }
                (Action::SpawnExotic(recipe), Tap::Action(Receipt::ExoticSpawned(id))) => {
                    let a = w.exotics().unwrap().get(id).unwrap();
                    assert_eq!(a.recipe, recipe);
                    StudioFrame::living_exotic(recipe, a.organism().blueprint.stage)
                        .unwrap()
                        .idle_a
                }
                other => {
                    panic!("actual Life click must produce exact native species receipt {other:?}")
                }
            };
            let mut close = camera;
            close.zoom_at(side, pane, point, 4.0);
            let serialized = j.encode();
            assert_eq!(&serialized[..4], b"ABJ8");
            let state = w.canonical_bytes().unwrap();
            let packet = ui.world_only_frame_at_progress(&w, &atlas, close, pane, 1.0);
            let uv = atlas.uv(frame);
            // Use the resident sprite's pixel box independently of the total
            // atlas width. Auxiliary texture columns must not shift the pose.
            let [x, y, width, height] = atlas.rect(frame);
            for (i, n) in [x, y, x + width, y + height].into_iter().enumerate() {
                let axis = [atlas.image.width, atlas.image.height][i % 2];
                assert!((uv[i] * axis as f32 - n as f32).abs() < 0.001);
            }
            assert_eq!(
                packet
                    .iter()
                    .filter(|q| q.flags == 2
                        && [q.u0, q.v0, q.u1, q.v1]
                            .into_iter()
                            .zip(uv)
                            .all(|(a, b)| (a - b).abs() < 0.000001))
                    .count(),
                1
            );
            assert_eq!(j.encode(), serialized);
            assert_eq!(w.canonical_bytes().unwrap(), state);
            let (mut cj, mut cold) = Journal::reopen(&serialized).unwrap();
            assert_eq!(cold.canonical_bytes().unwrap(), state);
            assert_eq!(cj.encode(), serialized);
            assert_eq!(
                ui.world_only_frame_at_progress(&cold, &atlas, close, pane, 1.0),
                packet
            );
            for _ in 0..6 {
                j.advance(&mut w).unwrap();
                cj.advance(&mut cold).unwrap();
                assert_eq!(
                    w.canonical_bytes().unwrap(),
                    cold.canonical_bytes().unwrap()
                );
                assert_eq!(j.encode(), cj.encode());
            }
        }
    }
}
