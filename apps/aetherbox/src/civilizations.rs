//! Bounded planar civilization simulation. Terrain is always sampled from
//! the owning World, not duplicated here.
use eidolith::{
    combat::{apply_strike_to_combatant, CombatEventBuffer, Combatant, CriticalContext, Element},
    cortex::{
        ActivationKind, AgentHandle, ControllerMode, CortexRuntime, NetworkDescriptor,
        TemplateHandle,
    },
    entropy::{EntropyCell, EntropyMaterial},
    hyperion::ChunkCoord,
    mnemosyne::{EpisodeRecord, MemoryBudgetConfig, MemoryStore, WorkingEntry},
    synapse::{inspect_agent, FlightRecord, FlightRecorder, NeuralSnapshot},
};
use std::collections::VecDeque;

/// Working state for app-private rolling checkpoints only. No journal format changes.
pub(crate) mod freezer;

#[path = "civilizations_frontier.rs"]
mod frontier;
mod rotation;
pub use rotation::CivicCrop;
pub use frontier::{CivicAddress, CivicSupply};
pub use frontier::{CivicBuilding, CivicBuildingKind, CivicField, CivicFreight, CivicLane, CivicRole, CivicTask};
#[path = "civilizations_campaign.rs"]
mod campaign;
pub use campaign::{Campaign, CampaignPhase};

#[cfg(any(test, feature = "private-durable-preview"))]
#[path = "staged_siege_custody.rs"]
mod staged_siege_custody;

const MAX_TOWNS: usize = 12;
const MAX_WORKERS: usize = MAX_TOWNS * 16;
const MAX_EVENTS: usize = 128;
const MAX_STOCK: u16 = 512;
type Tile = (u16, u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Culture {
    Dawnfolk,
    Stonekin,
    Verdant,
    Emberborn,
    Mycelial,
    Rivetkin,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Traits {
    pub food_yield: u16,
    pub wood_yield: u16,
    pub stone_yield: u16,
    pub heat_limit: i16,
    pub attack: u16,
}

impl Culture {
    /// Historical creator palette and the original four starter bands.
    pub const ALL: [Self; 4] = [
        Self::Dawnfolk,
        Self::Stonekin,
        Self::Verdant,
        Self::Emberborn,
    ];
    /// Playable by ordinary founding or charter. Lantern Kin require an uplift.
    pub const DOMINION: [Self; 5] = [
        Self::Dawnfolk, Self::Stonekin, Self::Verdant, Self::Emberborn, Self::Rivetkin,
    ];
    /// Stable wire order, shared by templates, paid industry and settlement parties.
    pub const PEOPLES: [Self; 6] = [
        Self::Dawnfolk, Self::Stonekin, Self::Verdant, Self::Emberborn, Self::Mycelial, Self::Rivetkin,
    ];
    pub const fn name(self) -> &'static str {
        [
            "Dawnfolk",
            "Stonekin",
            "Verdant",
            "Emberborn",
            "Lantern Kin",
            "Rivetkin",
        ][self as usize]
    }
    pub const fn traits(self) -> Traits {
        match self {
            Self::Dawnfolk => Traits {
                food_yield: 3,
                wood_yield: 1,
                stone_yield: 1,
                heat_limit: 470,
                attack: 5,
            },
            Self::Stonekin => Traits {
                food_yield: 1,
                wood_yield: 1,
                stone_yield: 4,
                heat_limit: 570,
                attack: 7,
            },
            Self::Verdant => Traits {
                food_yield: 2,
                wood_yield: 4,
                stone_yield: 1,
                heat_limit: 420,
                attack: 4,
            },
            Self::Emberborn => Traits {
                food_yield: 1,
                wood_yield: 1,
                stone_yield: 2,
                heat_limit: 820,
                attack: 10,
            },
            Self::Rivetkin => Traits {
                food_yield: 2,
                wood_yield: 2,
                stone_yield: 2,
                heat_limit: 510,
                attack: 6,
            },
            Self::Mycelial => Traits {
                food_yield: 4,
                wood_yield: 1,
                stone_yield: 1,
                heat_limit: 360,
                attack: 3,
            },
        }
    }
    /// Culture-specific paid wood and stone recipe for constructing the next house.
    /// Camp -> Hamlet uses the baseline (12, 8) recipe so existing starter
    /// fixtures keep exact resource timing; later upgrades specialize by culture.
    pub const fn house_recipe(self) -> (u16, u16) {
        self.house_recipe_for(2)
    }

    pub const fn house_recipe_for(self, current_houses: u8) -> (u16, u16) {
        if current_houses <= 1 {
            return (12, 8);
        }
        match self {
            Self::Dawnfolk => (12, 8),
            Self::Stonekin => (8, 14),
            Self::Verdant => (16, 6),
            Self::Emberborn => (10, 12),
            Self::Mycelial => (12, 6),
            Self::Rivetkin => (9, 9),
        }
    }
}

/// Deterministic actor name derived strictly from authoritative worker ID and
/// culture. Because no separate string buffer is stored, names survive
/// save/reopen and replay identically across towns, voyages, and Chronicle.
pub fn worker_name(id: u32, culture: Culture) -> String {
    const FIRST: [[&str; 12]; Culture::PEOPLES.len()] = [
        [
            "Alden", "Bram", "Cora", "Daren", "Elise", "Fenn", "Garrin", "Hana", "Ivar", "Jora",
            "Kael", "Lina",
        ],
        [
            "Boric", "Dagna", "Erik", "Fald", "Grun", "Hilda", "Krag", "Maren", "Orin", "Ragna",
            "Thorn", "Ulf",
        ],
        [
            "Aerin", "Brial", "Caelen", "Dria", "Elan", "Faen", "Lira", "Mylo", "Nera", "Oren",
            "Syla", "Taren",
        ],
        [
            "Ashk", "Brak", "Cind", "Durn", "Emra", "Fyrn", "Ghor", "Kraz", "Malk", "Pyra",
            "Rusk", "Varn",
        ],
        [
            "Capel", "Dusk", "Glowe", "Hyph", "Lumi", "Morel", "Nimb", "Pell", "Quin", "Spora",
            "Umbr", "Vael",
        ],
        [
            "Pip", "Skiv", "Nib", "Vexa", "Bix", "Jex", "Tizzle", "Kip", "Pella", "Vink",
            "Giz", "Bree",
        ],
    ];
    const LAST: [[&str; 12]; Culture::PEOPLES.len()] = [
        [
            "Sunward", "Millwright", "Alder", "Barrow", "Tiller", "Brighton", "Fairfield", "Oakhart",
            "Read", "Vane", "Warden", "Hearth",
        ],
        [
            "Deepcut", "Irondelve", "Slate", "Quarryman", "Flint", "Bolder", "Anvil", "Mason",
            "Granite", "Cairn", "Pick", "Ridge",
        ],
        [
            "Mossbough", "Greenleaf", "Briar", "Fern", "Willow", "Thicket", "Canopy", "Root",
            "Reed", "Dew", "Bark", "Glade",
        ],
        [
            "Cinder", "Basalt", "Forger", "Kiln", "Soot", "Ember", "Slag", "Pyre", "Obsidian",
            "Crag", "Tongs", "Coal",
        ],
        [
            "Veil", "Lantern", "Mycel", "Spore", "Hollow", "Mist", "Grove", "Gleam", "Shroud",
            "Shelf", "Moss", "Dewdrop",
        ],
        [
            "Copperpot", "Locket", "Wick", "Cogwheel", "Bottlecap", "Pinion", "Crank", "Rivet",
            "Flintfuse", "Brasswhistle", "Ticktock", "Bellows",
        ],
    ];
    let c = culture as usize;
    let first = FIRST[c][(id as usize) % 12];
    let last = LAST[c][((id as usize) / 12 + c) % 12];
    format!("{first} {last}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum SettlementStage {
    Camp = 0,
    Hamlet = 1,
    Town = 2,
    Stronghold = 3,
}
impl SettlementStage {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Camp => "Camp",
            Self::Hamlet => "Hamlet",
            Self::Town => "Town",
            Self::Stronghold => "Stronghold",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum BuildStage {
    Foundation = 0,
    Framing = 1,
    Finishing = 2,
}
impl BuildStage {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Foundation => "Foundation",
            Self::Framing => "Framing",
            Self::Finishing => "Finishing",
        }
    }
}

/// Active construction project paid for up front from real town reserves.
/// Workers at/near the town center advance progress until completion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConstructionSite {
    pub target_houses: u8,
    pub progress: u8,
    pub required: u8,
    pub wood_paid: u16,
    pub stone_paid: u16,
}
impl ConstructionSite {
    pub const REQUIRED_WORK: u8 = 3;
    pub const fn stage(self) -> BuildStage {
        match self.progress {
            0 => BuildStage::Foundation,
            1 => BuildStage::Framing,
            _ => BuildStage::Finishing,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum DisputeCause {
    SupplyShortage = 1,
    ContestedBorder = 2,
    RaidRetaliation = 3,
}
impl DisputeCause {
    pub const fn label(self) -> &'static str {
        match self {
            Self::SupplyShortage => "supply shortage",
            Self::ContestedBorder => "contested border",
            Self::RaidRetaliation => "raid retaliation",
        }
    }
    pub const fn from_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(Self::SupplyShortage),
            2 => Some(Self::ContestedBorder),
            3 => Some(Self::RaidRetaliation),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CivicDecisionKind {
    CommissionedBuild = 1,
    CompletedHouse = 2,
    CompletedWorkshop = 3,
    FortifiedHarbor = 4,
    DispatchedCaravan = 5,
    DispatchedVoyage = 6,
    DispatchedSiege = 7,
    DeclaredDispute = 8,
    SignedAlliance = 9,
    SignedTruce = 10,
    FortBreached = 11,
    RationedStores = 12,
}
impl CivicDecisionKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::CommissionedBuild => "commissioned build",
            Self::CompletedHouse => "completed house",
            Self::CompletedWorkshop => "completed workshop",
            Self::FortifiedHarbor => "fortified harbor",
            Self::DispatchedCaravan => "dispatched caravan",
            Self::DispatchedVoyage => "dispatched voyage",
            Self::DispatchedSiege => "dispatched siege",
            Self::DeclaredDispute => "declared dispute",
            Self::SignedAlliance => "signed alliance",
            Self::SignedTruce => "signed truce",
            Self::FortBreached => "fort breached",
            Self::RationedStores => "rationed stores",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CivicDecision {
    pub tick: u64,
    pub town: u32,
    pub other: u32,
    pub kind: CivicDecisionKind,
    pub actor_id: u32,
    pub value: u32,
}

const MAX_DECISIONS: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Job {
    Forage,
    Fell,
    Quarry,
    Patrol,
    Rest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Worker {
    pub id: u32,
    pub town: u32,
    pub x: u16,
    pub y: u16,
    pub hp: u16,
    pub job: Job,
    brain: AgentHandle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Town {
    pub id: u32,
    pub culture: Culture,
    pub x: u16,
    pub y: u16,
    pub food: u16,
    pub wood: u16,
    pub stone: u16,
    pub houses: u8,
    pub residents: u8,
    pub radius: u8,
    pub hungry_ticks: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Relation {
    Neutral,
    Trade,
    War,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum EventKind {
    Founded,
    Birth,
    House,
    Trade,
    War,
    Truce,
    Strike,
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub tick: u64,
    pub town: u32,
    pub other: u32,
    pub kind: EventKind,
    pub value: u32,
}

pub const FORT_WOOD_COST: u16 = 12;
pub const FORT_STONE_COST: u16 = 16;
pub const FORT_MAX_HP: u16 = 100;
const FORT_REACH: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FortError {
    UnknownTown,
    EmptyTown,
    UnsafeSite,
    AlreadyFortified,
    InsufficientSupplies,
}

pub const DECREE_COOLDOWN_TICKS: u64 = 24;
pub const TRUCE_TICKS: u64 = 64;
const MAX_ACCORD_EVENTS: usize = 64;
const MAX_GRIEVANCE: u16 = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Decree {
    Truce,
    Alliance,
    Dissolve,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Accord {
    #[default]
    None,
    Truce {
        until_tick: u64,
    },
    Alliance,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecreeError {
    UnknownVillage,
    SameVillage,
    EmptyVillage,
    CoolingDown,
    NoChange,
    TickOverflow,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum AccordEventKind {
    TruceDecreed,
    AllianceDecreed,
    AllianceDissolved,
    TruceExpired,
    AlliedAid,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccordEvent {
    pub tick: u64,
    pub a: u32,
    pub b: u32,
    pub kind: AccordEventKind,
    pub value: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerritorialPressure {
    pub hunger_trigger: u16,
    pub grievance_trigger: u16,
    pub outer_contact: u8,
}
impl Culture {
    pub const fn territorial_pressure(self) -> TerritorialPressure {
        match self {
            Self::Dawnfolk => TerritorialPressure {
                hunger_trigger: 24,
                grievance_trigger: 24,
                outer_contact: 1,
            },
            Self::Stonekin => TerritorialPressure {
                hunger_trigger: 16,
                grievance_trigger: 20,
                outer_contact: 1,
            },
            Self::Verdant => TerritorialPressure {
                hunger_trigger: 32,
                grievance_trigger: 28,
                outer_contact: 0,
            },
            Self::Emberborn => TerritorialPressure {
                hunger_trigger: 8,
                grievance_trigger: 16,
                outer_contact: 2,
            },
            Self::Rivetkin => TerritorialPressure {
                hunger_trigger: 18,
                grievance_trigger: 22,
                outer_contact: 2,
            },
            Self::Mycelial => TerritorialPressure {
                hunger_trigger: 40,
                grievance_trigger: 30,
                outer_contact: 0,
            },
        }
    }
}

type BridgePermissions<'a> = (
    &'a crate::footbridges::Footbridges,
    &'a std::collections::BTreeMap<u32, u32>,
);

pub const VOYAGE_WOOD: u16 = 6;
pub const VOYAGE_FOOD: u16 = 4;
pub const SUPPLY_FOOD: u16 = 12;
pub const SIEGE_WOOD: u16 = 8;
pub const SIEGE_STONE: u16 = 4;
pub const SIEGE_FOOD: u16 = 4;
const MAX_VOYAGES: usize = 3;
const MAX_MARITIME_EVENTS: usize = 48;
const MAX_SEA_STEPS: u8 = 32;
const MAX_SEA_SEARCH: usize = 768;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoyageError {
    MissingTown,
    IncompatibleTowns,
    Busy,
    NoBed,
    Supplies,
    Harbor,
    NoSeaLane,
    NoPassenger,
    NotAtWar,
    NotAllied,
}
impl VoyageError {
    pub const fn label(self) -> &'static str {
        match self {
            Self::MissingTown => "Settlement missing",
            Self::IncompatibleTowns => "Settlements cannot make this voyage",
            Self::Busy => "Port or voyage capacity busy",
            Self::NoBed => "No bed at destination",
            Self::Supplies => "Insufficient voyage supplies",
            Self::Harbor => "Unsafe berth",
            Self::NoSeaLane => "No navigable sea lane",
            Self::NoPassenger => "No healthy worker at origin berth",
            Self::NotAtWar => "Towns are not at war",
            Self::NotAllied => "Towns are not allied",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoyagePhase {
    Outbound,
    Returning,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VoyagePurpose {
    #[default]
    Migration,
    Raid,
    Supply,
    Siege,
}
impl VoyagePurpose {
    fn wood_cost(self) -> u16 {
        if self == Self::Siege {
            SIEGE_WOOD
        } else {
            VOYAGE_WOOD
        }
    }

    fn stone_cost(self) -> u16 {
        if self == Self::Siege {
            SIEGE_STONE
        } else {
            0
        }
    }

    fn food_cost(self) -> u16 {
        if self == Self::Siege {
            SIEGE_FOOD
        } else {
            VOYAGE_FOOD + self.cargo_food()
        }
    }

    fn food_required(self, residents: u8) -> u16 {
        u16::from(residents) * 2 + self.food_cost()
    }

    fn cargo_food(self) -> u16 {
        if self == Self::Supply {
            SUPPLY_FOOD
        } else {
            0
        }
    }
}

/// A read-only launch check for the current terrain and civic state, not a
/// reservation or a forecast that the route will stay open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoyagePreview {
    pub blocker: Option<VoyageError>,
    pub wood_cost: u16,
    pub food_cost: u16,
    /// Includes the food that must remain at the origin after launch.
    pub food_required: Option<u16>,
    /// The native validator's chosen worker, when all checks succeed.
    pub passenger: Option<u32>,
    pub route_edges: Option<usize>,
}

struct VoyagePlan {
    from: usize,
    worker: usize,
    start: Tile,
    route: Vec<Tile>,
    cargo_food: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MaritimeKind {
    Launched,
    Blocked,
    TurningBack,
    Arrived,
    Returned,
    Delivered,
    Reclaimed,
    FortBreached,
    Lost,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaritimeEvent {
    pub purpose: VoyagePurpose,
    pub cargo_food: u16,
    pub tick: u64,
    pub origin: u32,
    pub destination: u32,
    pub passenger: u32,
    pub kind: MaritimeKind,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Voyage {
    pub purpose: VoyagePurpose,
    pub cargo_food: u16,
    pub origin: u32,
    pub destination: u32,
    pub passenger: u32,
    pub position: Tile,
    pub phase: VoyagePhase,
    route: Vec<Tile>,
    cursor: usize,
    blocked: u8,
}

pub(crate) fn navigable(c: &EntropyCell) -> bool {
    c.water_mu >= 160 && c.ice_mu < 64 && c.lava_mu == 0 && !c.burning
}
pub(crate) fn sea_route(
    side: u16,
    from: Tile,
    to: Tile,
    terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Option<Vec<Tile>> {
    if distance(from, to) > u32::from(MAX_SEA_STEPS) {
        return None;
    }
    let mut seen = std::collections::BTreeMap::from([(from, from)]);
    let mut search = VecDeque::from([(from, 0u8)]);
    while let Some((p, steps)) = search.pop_front() {
        if steps >= MAX_SEA_STEPS {
            continue;
        }
        for (dx, dy) in [(1i16, 0i16), (0, 1), (-1, 0), (0, -1)] {
            let (Some(x), Some(y)) = (p.0.checked_add_signed(dx), p.1.checked_add_signed(dy))
            else {
                continue;
            };
            let next = (x, y);
            if x >= side || y >= side || seen.contains_key(&next) {
                continue;
            }
            if next == to && steps > 0 {
                let mut route = vec![to, p];
                let mut at = p;
                while at != from {
                    at = *seen.get(&at)?;
                    route.push(at);
                }
                route.reverse();
                return Some(route);
            }
            if seen.len() >= MAX_SEA_SEARCH
                || distance(next, to) + u32::from(steps) + 1 > u32::from(MAX_SEA_STEPS)
                || !terrain(x, y).is_some_and(|c| navigable(&c))
            {
                continue;
            }
            seen.insert(next, p);
            search.push_back((next, steps + 1));
        }
    }
    None
}

const MAX_LEADERSHIP_EVENTS: usize = 64;
const AID_TENURE_TICKS: u64 = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CivicLeader {
    pub worker_id: u32,
    pub since_tick: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LeadershipEvent {
    pub tick: u64,
    pub town: u32,
    pub previous: Option<u32>,
    pub next: Option<u32>,
}

#[derive(Default)]
struct SlotHistory {
    generations: Vec<u32>,
    free: Vec<u32>,
    consistent: bool,
}

impl SlotHistory {
    fn acquired(&mut self, h: AgentHandle) {
        if self.consistent {
            let expect = self.free.pop().unwrap_or(self.generations.len() as u32);
            let generation = self
                .generations
                .get(expect as usize)
                .map_or(1, |g| g.wrapping_add(1).max(1));
            self.consistent = (h.index, h.generation) == (expect, generation);
            if self.consistent {
                if expect as usize == self.generations.len() {
                    self.generations.push(generation);
                } else {
                    self.generations[expect as usize] = generation;
                }
            }
        }
    }
    fn released(&mut self, h: AgentHandle) {
        if self.consistent {
            self.consistent = self.generations.get(h.index as usize) == Some(&h.generation)
                && !self.free.contains(&h.index);
            if self.consistent {
                self.free.push(h.index);
            }
        }
    }
}

pub struct Civilizations {
    // Observational history, outside authoritative hashes and legacy
    // checkpoints. Private Frontier checkpoints retain the entire book.
    pub(crate) households: Option<crate::kinship::Households>,
    pub(crate) heritage: Option<crate::lineage::Heritage>,
    seed: u64,
    side: u16,
    ruleset: crate::Ruleset,
    tick: u64,
    next_id: u32,
    towns: Vec<Town>,
    frontier: Option<frontier::Frontier>,
    councils: campaign::Councils,
    fortified: Vec<bool>,
    fort_hp: Vec<u16>,
    construction: Vec<Option<ConstructionSite>>,
    leaders: Vec<Option<CivicLeader>>,
    leadership_events: VecDeque<LeadershipEvent>,
    decisions: VecDeque<CivicDecision>,
    workers: Vec<Worker>,
    events: VecDeque<Event>,
    relations: Vec<Vec<Relation>>,
    accords: Vec<Vec<Accord>>,
    last_decrees: Vec<Vec<Option<u64>>>,
    grievances: Vec<Vec<u16>>,
    dispute_causes: Vec<Vec<Option<DisputeCause>>>,
    accord_events: VecDeque<AccordEvent>,
    templates: [Option<TemplateHandle>; Culture::PEOPLES.len()],
    cortex: CortexRuntime,
    slot_history: SlotHistory,
    memory: MemoryStore,
    flight: FlightRecorder,
    flight_history: civic_history_checkpoint::FlightHistory,
    voyages: Vec<Voyage>,
    land_caravans: LandCaravans,
    migration: migrant_custody::MigrationCustody,
    maritime_events: VecDeque<MaritimeEvent>,
}

const INCIDENT_COOLDOWN: u64 = 28;
const CAUTION_TICKS: u64 = 14;
const CAUTION_RADIUS: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EnvironmentalIncident {
    Fire,
    Flood,
}
impl EnvironmentalIncident {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fire => "fire",
            Self::Flood => "flood",
        }
    }
    const fn memory_code(self) -> u16 {
        match self {
            Self::Fire => 0x401,
            Self::Flood => 0x402,
        }
    }
    fn from_cell(cell: EntropyCell) -> Option<Self> {
        if cell.burning {
            Some(Self::Fire)
        } else if cell.water_mu > 32 {
            Some(Self::Flood)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnvironmentalMemory {
    pub tick: u64,
    pub kind: EnvironmentalIncident,
    pub x: u16,
    pub y: u16,
}
impl EnvironmentalMemory {
    fn from_episode(record: &EpisodeRecord) -> Option<Self> {
        let kind = match record.kind_id {
            0x401 => EnvironmentalIncident::Fire,
            0x402 => EnvironmentalIncident::Flood,
            _ => return None,
        };
        Some(Self {
            tick: record.tick,
            kind,
            x: u16::try_from(record.cell_x).ok()?,
            y: u16::try_from(record.cell_y).ok()?,
        })
    }
}

// A one-use digest of just the native brain and memory owners at the
// civic flight recorder boundary. It never enters a save or a later tick.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct NeuralDigest {
    tick: u64,
    next_id: u32,
    live: usize,
    cortex: u64,
    memory: u64,
}

fn incident_near(
    tile: Tile,
    side: u16,
    ruleset: crate::Ruleset,
    frontier: bool,
    terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Option<(EnvironmentalIncident, Tile)> {
    let center = terrain(tile.0, tile.1)?;
    [(0i16, 0i16), (-1, 0), (0, -1), (1, 0), (0, 1)]
        .into_iter()
        .find_map(|(dx, dy)| {
            let (x, y) = (
                tile.0.checked_add_signed(dx)?,
                tile.1.checked_add_signed(dy)?,
            );
            if x >= side || y >= side {
                return None;
            }
            let cell = terrain(x, y)?;
            let kind = EnvironmentalIncident::from_cell(cell)?;
            if ruleset == crate::Ruleset::V020
                && kind == EnvironmentalIncident::Flood
                && (dx != 0 || dy != 0)
                // In Frontier a dry bank above the water is usable, including
                // harbors. Floodwater on or above it still prompts shelter.
                && (cell.elevation_cm < center.elevation_cm.saturating_sub(60)
                    || (frontier && center.water_mu == 0 && cell.elevation_cm < center.elevation_cm))
            {
                return None;
            }
            Some((kind, (x, y)))
        })
}

fn safe(c: &EntropyCell, traits: Traits) -> bool {
    !c.burning
        && c.lava_mu == 0
        && c.water_mu <= 32
        && c.temp_d10 <= traits.heat_limit
        && c.material.is_solid()
}
#[derive(Clone, Copy)]
pub(crate) enum CivicWorkOrder {
    Farmhand(Tile),
    CouncilRendezvous,
}

// A farmhand never routes globally, crosses an unvalidated tile, or
// persists a path that could become stale after a terrain edit.
const FARM_ROUTE_RADIUS: i32 = 6;

fn farm_step(
    side: u16,
    home: Tile,
    from: Tile,
    target: Tile,
    traits: Traits,
    terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
) -> Option<Tile> {
    const SPAN: usize = (2 * FARM_ROUTE_RADIUS + 1) as usize;
    let index = |(x, y): Tile| {
        let dx = i32::from(x) - i32::from(home.0) + FARM_ROUTE_RADIUS;
        let dy = i32::from(y) - i32::from(home.1) + FARM_ROUTE_RADIUS;
        (x < side && y < side && (0..SPAN as i32).contains(&dx) && (0..SPAN as i32).contains(&dy))
            .then(|| dy as usize * SPAN + dx as usize)
    };
    let start = index(from)?;
    let goal = index(target)?;
    if start == goal || !terrain(target.0, target.1).is_some_and(|c| safe(&c, traits)) {
        return None;
    }
    let mut seen = [false; SPAN * SPAN];
    let mut queue = VecDeque::with_capacity(SPAN * SPAN);
    seen[start] = true;
    queue.push_back((from, from));
    while let Some(((x, y), first)) = queue.pop_front() {
        for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
            let (Some(nx), Some(ny)) = (x.checked_add_signed(dx), y.checked_add_signed(dy)) else {
                continue;
            };
            let point = (nx, ny);
            let Some(next) = index(point) else { continue };
            if seen[next] {
                continue;
            }
            seen[next] = true;
            if !terrain(nx, ny).is_some_and(|c| safe(&c, traits)) {
                continue;
            }
            let first = if (x, y) == from { point } else { first };
            if next == goal {
                return Some(first);
            }
            queue.push_back((point, first));
        }
    }
    None
}

fn distance(a: Tile, b: Tile) -> u32 {
    u32::from(a.0.abs_diff(b.0)) + u32::from(a.1.abs_diff(b.1))
}
fn food(c: &EntropyCell) -> bool {
    c.vegetation_mu > 0 || (c.material == EntropyMaterial::Soil && c.soil_moisture_mu >= 12)
}
fn wood(c: &EntropyCell) -> bool {
    c.material == EntropyMaterial::Timber || c.vegetation_mu >= 18
}
fn stone(c: &EntropyCell) -> bool {
    matches!(
        c.material,
        EntropyMaterial::Stone | EntropyMaterial::Rubble | EntropyMaterial::FirebreakStone
    )
}

// A bounded straight two-leg route in either axis order. This is a local
// exchange, not a claim to model a visual caravan or longer trade network.
fn surveyed_route(a: Town, b: Town, terrain: &impl Fn(u16, u16) -> Option<EntropyCell>) -> bool {
    [true, false].into_iter().any(|x_first| {
        let (mut x, mut y) = (a.x, a.y);
        for _ in 0..=14 {
            if !terrain(x, y)
                .is_some_and(|c| safe(&c, a.culture.traits()) && safe(&c, b.culture.traits()))
            {
                return false;
            }
            if (x, y) == (b.x, b.y) {
                return true;
            }
            if (x_first && x != b.x) || y == b.y {
                if x < b.x {
                    x += 1;
                } else {
                    x -= 1;
                }
            } else if y < b.y {
                y += 1;
            } else {
                y -= 1;
            }
        }
        false
    })
}

impl Civilizations {
    pub fn new(seed: u64, side: u16) -> Self {
        Self::new_with_ruleset(seed, side, crate::Ruleset::V010)
    }

    pub fn new_with_ruleset(seed: u64, side: u16, ruleset: crate::Ruleset) -> Self {
        Self::new_with_frontier(seed, side, ruleset, false)
    }

    pub fn new_with_frontier(seed: u64, side: u16, ruleset: crate::Ruleset, frontier: bool) -> Self {
        let frontier = frontier && ruleset == crate::Ruleset::V020;
        // Older states hash all twelve relation rows, including unused ones.
        let n = if frontier { 0 } else { MAX_TOWNS };
        let mut cortex = CortexRuntime::new(seed, if frontier {
            usize::from(side).pow(2).saturating_mul(4)
        } else { MAX_WORKERS });
        let mut templates = [None; Culture::PEOPLES.len()];
        // Each network has an independent seed. Appending a sixth template
        // consumes no shared randomness and preserves the previous handles.
        for culture in Culture::PEOPLES {
            let tag = u64::from(culture as u8) + 1;
            templates[culture as usize] = NetworkDescriptor::dense_seeded(
                tag,
                8,
                6,
                5,
                true,
                ActivationKind::HardTanh,
                ActivationKind::ClampedLinear,
                seed ^ tag,
                0.55,
            )
            .ok()
            .and_then(|d| cortex.register_template(&d).ok());
        }
        Self {
            seed,
            side,
            ruleset,
            tick: 0,
            next_id: 1,
            towns: Vec::new(),
            frontier: frontier.then(frontier::Frontier::default),
            councils: Default::default(),
            households: None,
            heritage: None,
            fortified: vec![false; n],
            fort_hp: vec![0; n],
            construction: vec![None; n],
            leaders: vec![None; n],
            leadership_events: VecDeque::new(),
            decisions: VecDeque::new(),
            workers: Vec::new(),
            events: VecDeque::new(),
            relations: vec![vec![Relation::Neutral; n]; n],
            accords: vec![vec![Accord::None; n]; n],
            last_decrees: vec![vec![None; n]; n],
            grievances: vec![vec![0; n]; n],
            dispute_causes: vec![vec![None; n]; n],
            accord_events: VecDeque::new(),
            templates,
            cortex,
            slot_history: SlotHistory {
                consistent: true,
                ..SlotHistory::default()
            },
            memory: MemoryStore::new(MemoryBudgetConfig::compact()),
            flight: FlightRecorder::new(128),
            flight_history: civic_history_checkpoint::FlightHistory::default(),
            voyages: Vec::new(),
            land_caravans: LandCaravans::default(),
            migration: Default::default(),
            maritime_events: VecDeque::new(),
        }
    }

    pub fn towns(&self) -> &[Town] {
        &self.towns
    }
    pub fn workers(&self) -> &[Worker] {
        &self.workers
    }
    pub fn events(&self) -> impl DoubleEndedIterator<Item = &Event> {
        self.events.iter()
    }
    pub fn flight_record(&self) -> Option<FlightRecord> {
        self.flight.latest()
    }

    fn remember(&mut self, town: u32, other: u32, kind: EventKind, value: u32) {
        if self.is_frontier(){
            // The Chronicle closes at the start of the next tick. Census
            // readers must see this tick too, even after the event ring wraps.
            let slot=match kind {
                EventKind::Birth=>Some(0),
                EventKind::Lost=>Some(1),
                EventKind::Trade=>Some(2),
                EventKind::War=>Some(3),
                _=>None,
            };
            if let Some(i)=slot{self.councils.totals[i]+=1;}
        }
        if self.events.len() == MAX_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(Event {
            tick: self.tick,
            town,
            other,
            kind,
            value,
        });
    }

    fn add_worker(&mut self, town: u32, culture: Culture, tile: Tile) -> Option<u32> {
        if self.workers.len() >= self.cortex.max_agents() {
            return None;
        }
        let id = self.next_id;
        let template = self.templates[culture as usize]?;
        let brain = self
            .cortex
            .create_agent(
                template,
                u64::from(id),
                ControllerMode::FrozenInference,
                false,
                self.seed ^ u64::from(id),
                0.03,
            )
            .ok()?;
        self.next_id += 1;
        self.slot_history.acquired(brain);
        self.workers.push(Worker {
            id,
            town,
            x: tile.0,
            y: tile.1,
            hp: 100,
            job: Job::Rest,
            brain,
        });
        Some(id)
    }

    pub fn found(
        &mut self,
        culture: Culture,
        x: u16,
        y: u16,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Option<u32> {
        let founders = if self.is_frontier() { 5 } else { 3 };
        self.found_band(culture, x, y, founders, terrain)
    }

    pub(crate) fn found_band(
        &mut self,
        culture: Culture,
        x: u16,
        y: u16,
        founders: usize,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Option<u32> {
        if !(3..=7).contains(&founders) || (culture == Culture::Rivetkin && self.heritage.is_none()) {
            return None;
        }
        if !self.can_found_at((x, y))
            || self.workers.len() + founders > self.cortex.max_agents()
            || x >= self.side
            || y >= self.side
            || self
                .towns
                .iter()
                .any(|town| distance((x, y), (town.x, town.y)) < 6)
            || !terrain(x, y).is_some_and(|c| safe(&c, culture.traits()))
        {
            return None;
        }
        let id = self.towns.len() as u32 + 1;
        let first = self.workers.len();
        for _ in 0..founders {
            if self.add_worker(id, culture, (x, y)).is_none() {
                for worker in self.workers.drain(first..) {
                    if self.cortex.destroy_agent(worker.brain).is_ok() {
                        self.slot_history.released(worker.brain);
                    }
                }
                return None;
            }
        }
        self.towns.push(Town {
            id,
            culture,
            x,
            y,
            food: 18,
            wood: 4,
            stone: 4,
            houses: 1,
            residents: founders as u8,
            radius: 3,
            hungry_ticks: 0,
        });
        self.register_hall(None);
        if let Some(h) = &mut self.heritage {
            h.found(id, culture, &self.workers[first..]);
        }
        if let Some(book) = &mut self.households {
            for worker in &self.workers[first..] {
                book.founder(worker.id, id, self.tick);
            }
        }
        self.remember(id, 0, EventKind::Founded, founders as u32);
        self.update_leader(self.towns.len() - 1);
        Some(id)
    }

    pub fn is_fortified(&self, town: u32) -> bool {
        self.index(town).is_some_and(|index| self.fortified[index])
    }

    pub fn fort_hp(&self, town: u32) -> u16 {
        self.index(town).map_or(0, |index| self.fort_hp[index])
    }

    pub fn town_stage(
        &self,
        town: u32,
        workshop: crate::industry::WorkshopTier,
    ) -> Option<SettlementStage> {
        let index = self.index(town)?;
        let t = self.towns[index];
        if t.residents == 0 {
            return None;
        }
        Some(if self.fortified[index] && t.houses >= 3 {
            SettlementStage::Stronghold
        } else if t.houses >= 3 || (t.houses >= 2 && workshop >= crate::industry::WorkshopTier::Stonewright) {
            SettlementStage::Town
        } else if t.houses >= 2 {
            SettlementStage::Hamlet
        } else {
            SettlementStage::Camp
        })
    }

    pub fn construction(&self, town: u32) -> Option<ConstructionSite> {
        self.construction[self.index(town)?]
    }

    pub fn dispute_cause(&self, a: u32, b: u32) -> Option<DisputeCause> {
        let (a, b) = (self.index(a)?, self.index(b)?);
        (a != b).then_some(self.dispute_causes[a][b]).flatten()
    }

    pub fn decisions(&self) -> impl DoubleEndedIterator<Item = &CivicDecision> {
        self.decisions.iter()
    }

    pub fn leader_decisions(&self, town: u32) -> impl DoubleEndedIterator<Item = &CivicDecision> {
        self.decisions.iter().filter(move |d| d.town == town || d.other == town)
    }

    pub(crate) fn record_decision(
        &mut self,
        town: u32,
        other: u32,
        kind: CivicDecisionKind,
        actor_id: u32,
        value: u32,
    ) {
        if self.ruleset != crate::Ruleset::V020 {
            return;
        }
        if self.decisions.len() == MAX_DECISIONS {
            self.decisions.pop_front();
        }
        self.decisions.push_back(CivicDecision {
            tick: self.tick,
            town,
            other,
            kind,
            actor_id,
            value,
        });
    }

    /// Apply real swept-projectile combat damage from an active calamity to a
    /// live settlement worker. Returns true if the worker existed and took damage.
    pub fn apply_calamity_hit(&mut self, worker_id: u32, damage: u16, boss_id: u32) -> bool {
        if damage == 0 {
            return false;
        }
        let Some(slot) = self
            .workers
            .iter()
            .position(|w| w.id == worker_id && w.hp > 0 && !self.worker_away(w.id))
        else {
            return false;
        };
        let target = self.workers[slot];
        let mut defender = Combatant::new(
            target.id,
            target.town as u8,
            f32::from(target.x),
            f32::from(target.y),
            100.0,
        );
        defender.hp = f32::from(target.hp);
        let mut events = CombatEventBuffer::new(8);
        let _ = apply_strike_to_combatant(
            boss_id,
            f32::from(damage),
            0.0,
            Element::Fire,
            false,
            0.0,
            1.0,
            0.0,
            0.0,
            None,
            CriticalContext {
                seed: self.seed,
                tick: self.tick,
                weak_point: false,
                backstab: false,
                counter_attack: false,
                airborne_or_mounted: false,
            },
            &mut defender,
            &mut events,
            self.tick,
        );
        let after = defender.hp.max(0.0).round() as u16;
        let dealt = target.hp.saturating_sub(after);
        if dealt == 0 {
            return false;
        }
        self.workers[slot].hp = after;
        self.remember(target.town, 0, EventKind::Strike, u32::from(dealt));
        self.remove_lost();
        true
    }

    /// Pay native settlement supplies once. A living, on-site resident
    /// must be present; no stock is reserved or spent on a rejected command.
    pub fn build_fort(
        &mut self,
        town: u32,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<(), FortError> {
        let index = self.index(town).ok_or(FortError::UnknownTown)?;
        if self.fortified[index] {
            return Err(FortError::AlreadyFortified);
        }
        let site = self.towns[index];
        let traits = site.culture.traits();
        if site.residents == 0 {
            return Err(FortError::EmptyTown);
        }
        if !terrain(site.x, site.y).is_some_and(|cell| safe(&cell, traits)) {
            return Err(FortError::UnsafeSite);
        }
        if !self.workers.iter().any(|worker| {
            worker.town == town
                && worker.hp > 0
                && distance((worker.x, worker.y), (site.x, site.y)) <= FORT_REACH
                && !self.worker_away(worker.id)
                && terrain(worker.x, worker.y).is_some_and(|cell| safe(&cell, traits))
        }) {
            return Err(FortError::EmptyTown);
        }
        if site.wood < FORT_WOOD_COST || site.stone < FORT_STONE_COST {
            return Err(FortError::InsufficientSupplies);
        }
        self.towns[index].wood -= FORT_WOOD_COST;
        self.towns[index].stone -= FORT_STONE_COST;
        self.fortified[index] = true;
        self.fort_hp[index] = FORT_MAX_HP;
        let leader = self.leader(town).map_or(0, |l| l.worker_id);
        self.record_decision(town, 0, CivicDecisionKind::FortifiedHarbor, leader, u32::from(FORT_MAX_HP));
        Ok(())
    }

    fn wardglint_fort(&self, town_id: u32) -> Option<crate::wardglint::Fort> {
        let i = self.index(town_id)?;
        let town = self.towns[i];
        Some(crate::wardglint::Fort {
            town: town.id,
            tile: (town.x, town.y),
            fortified: self.fortified[i] && town.residents > 0,
            charge: town.wood,
        })
    }

    fn wardglint_unit(&self, w: &Worker) -> crate::wardglint::Unit {
        crate::wardglint::Unit {
            id: w.id,
            town: w.town,
            tile: (w.x, w.y),
            hp: w.hp,
            away: self.worker_away(w.id),
        }
    }

    pub(crate) fn wardglint_unit_at(
        &self,
        tile: crate::wardglint::Tile,
    ) -> Option<crate::wardglint::Unit> {
        let mut at = self
            .workers
            .iter()
            .filter(|w| w.hp > 0 && (w.x, w.y) == tile && !self.worker_away(w.id));
        match (at.next(), at.next()) {
            (Some(w), None) => Some(self.wardglint_unit(w)),
            _ => None,
        }
    }

    pub(crate) fn wardglint_emitter(
        &self,
        unit: crate::wardglint::Unit,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<crate::wardglint::Unit, crate::wardglint::Reject> {
        use crate::wardglint::{self, Reject};
        let fort = self.wardglint_fort(unit.town).ok_or(Reject::DormantFort)?;
        let defender = self
            .workers
            .iter()
            .find(|w| w.id == unit.id)
            .map(|w| self.wardglint_unit(w));
        let exact = wardglint::emitter(unit.town, self.side, fort, defender, &terrain)?;
        if fort.charge < wardglint::CHARGE_COST {
            return Err(Reject::NoCharge);
        }
        Ok(exact)
    }

    pub(crate) fn preview_wardglint(
        &self,
        request: crate::wardglint::Request,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<crate::wardglint::Plan, crate::wardglint::Reject> {
        use crate::wardglint::{self, Outcome, Reject};
        let fort = self
            .wardglint_fort(request.town)
            .ok_or(Reject::DormantFort)?;
        let plan = wardglint::plan(
            request,
            self.side,
            fort,
            |id| {
                self.workers
                    .iter()
                    .find(|w| w.id == id)
                    .map(|w| self.wardglint_unit(w))
            },
            |a, b| self.relation(a, b) == Some(Relation::War),
            terrain,
        )?;
        match plan.outcome {
            Outcome::Hit { victim, amount } if amount > 0 => {
                let victim = self
                    .workers
                    .iter()
                    .find(|w| w.id == victim && w.hp >= amount)
                    .ok_or(Reject::NotHostile)?;
                self.index(victim.town).ok_or(Reject::NotHostile)?;
                Ok(plan)
            }
            other => Err(Reject::NoHit(other)),
        }
    }

    pub(crate) fn wardglint(
        &mut self,
        request: crate::wardglint::Request,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<crate::wardglint::Plan, crate::wardglint::Reject> {
        use crate::wardglint::{Outcome, Reject};
        let i = self.index(request.town).ok_or(Reject::DormantFort)?;
        let town = self.towns[i];
        let upgrade = self.preview_wardglint(request, terrain)?;
        // No intervening mutation occurs between that live, read-only
        // authorization and this atomic civic commit.
        let (slot, bi, hostile, amount) = match upgrade.outcome {
            Outcome::Hit { victim, amount } if amount > 0 => {
                let slot = self
                    .workers
                    .iter()
                    .position(|w| w.id == victim && w.hp >= amount)
                    .ok_or(Reject::NotHostile)?;
                let hostile = self.workers[slot].town;
                let bi = self.index(hostile).ok_or(Reject::NotHostile)?;
                if self.relation(town.id, hostile) != Some(Relation::War) {
                    return Err(Reject::NotHostile);
                }
                (slot, bi, hostile, amount)
            }
            other => return Err(Reject::NoHit(other)),
        };
        self.towns[i].wood -= upgrade.cost;
        self.workers[slot].hp -= amount;
        self.grievances[bi][i] = self.grievances[bi][i]
            .saturating_add(amount)
            .min(MAX_GRIEVANCE);
        self.remember(town.id, hostile, EventKind::Strike, u32::from(amount));
        self.remove_lost();
        Ok(upgrade)
    }

    fn protected_contact(
        &self,
        defender: Worker,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> bool {
        let Some(index) = self.index(defender.town) else {
            return false;
        };
        let site = self.towns[index];
        let traits = site.culture.traits();
        self.fortified[index]
            && distance((defender.x, defender.y), (site.x, site.y)) <= FORT_REACH
            && terrain(site.x, site.y).is_some_and(|cell| safe(&cell, traits))
            && terrain(defender.x, defender.y).is_some_and(|cell| safe(&cell, traits))
    }

    pub fn leader(&self, town: u32) -> Option<CivicLeader> {
        self.leaders[self.index(town)?]
    }

    pub fn leadership_events(&self) -> impl DoubleEndedIterator<Item = &LeadershipEvent> {
        self.leadership_events.iter()
    }

    fn update_leader(&mut self, index: usize) {
        let town = self.towns[index].id;
        let previous = self.leaders[index].map(|l| l.worker_id);
        if previous.is_some_and(|id| {
            self.workers
                .iter()
                .any(|w| w.id == id && w.town == town && w.hp > 0)
        }) {
            return;
        }
        let candidate = self
            .workers
            .iter()
            .filter(|w| w.town == town && w.hp > 0 && !self.worker_away(w.id))
            .min_by_key(|w| (std::cmp::Reverse(w.hp), w.id))
            .map(|w| w.id);
        if candidate == previous {
            return;
        }
        self.leaders[index] = candidate.map(|worker_id| CivicLeader {
            worker_id,
            since_tick: self.tick,
        });
        if self.leadership_events.len() == MAX_LEADERSHIP_EVENTS {
            self.leadership_events.pop_front();
        }
        self.leadership_events.push_back(LeadershipEvent {
            tick: self.tick,
            town,
            previous,
            next: candidate,
        });
        if let Some(book) = &mut self.households {
            book.remember(self.tick, town, crate::kinship::FamilyChange::Leadership {
                previous,
                next: candidate,
            });
        }
    }

    fn established_leader_at_home(&self, town: Town) -> bool {
        self.leader(town.id).is_some_and(|l| {
            self.tick.saturating_sub(l.since_tick) >= AID_TENURE_TICKS
                && self.workers.iter().any(|w| {
                    w.id == l.worker_id
                        && w.town == town.id
                        && w.hp >= 70
                        && (w.x, w.y) == (town.x, town.y)
                })
                && !self.worker_away(l.worker_id)
        })
    }

    pub fn owner_at(&self, x: u16, y: u16) -> Option<u32> {
        if x >= self.side || y >= self.side {
            return None;
        }
        self.towns
            .iter()
            .filter(|t| t.residents != 0)
            .filter_map(|t| {
                (distance((x, y), (t.x, t.y)) <= u32::from(t.radius))
                    .then_some((distance((x, y), (t.x, t.y)), t.id))
            })
            .min()
            .map(|(_, id)| id)
    }

    fn index(&self, id: u32) -> Option<usize> {
        id.checked_sub(1)
            .map(|v| v as usize)
            .filter(|&i| i < self.towns.len())
    }

    pub fn relation(&self, a: u32, b: u32) -> Option<Relation> {
        Some(self.relations[self.index(a)?][self.index(b)?])
    }

    /// Typed direct observations from this worker's native MNEMOSYNE bank,
    /// oldest to newest. No player/other actor is identified by terrain data.
    pub fn environment_memories(
        &self,
        worker_id: u32,
    ) -> impl DoubleEndedIterator<Item = EnvironmentalMemory> + '_ {
        self.memory
            .inspect_readonly(u64::from(worker_id))
            .into_iter()
            .flat_map(|agent| agent.episodic.iter())
            .filter_map(EnvironmentalMemory::from_episode)
    }

    fn remember_incident(&mut self, id: u32, kind: EnvironmentalIncident, (x, y): Tile) {
        if self
            .environment_memories(id)
            .any(|record| self.tick.saturating_sub(record.tick) < INCIDENT_COOLDOWN)
        {
            return;
        }
        let _ = self.memory.record_episode(
            u64::from(id),
            EpisodeRecord {
                tick: self.tick,
                kind_id: kind.memory_code(),
                cell_x: i32::from(x),
                cell_y: i32::from(y),
                other_actor: 0,
                valence: -0.72,
                significance: 8,
            },
        );
    }

    pub fn neural_snapshot(&self, id: u32) -> Option<NeuralSnapshot> {
        let worker = self.workers.iter().find(|w| w.id == id)?;
        let culture = self.towns[self.index(worker.town)?].culture;
        inspect_agent(
            &self.cortex,
            self.templates[culture as usize]?,
            worker.brain,
            self.tick,
            32,
            Some(&self.memory),
            None,
        )
        .ok()
    }

    /// Legal relation is independent of commerce. Trade can coexist with a
    /// truce or alliance, but neither can coexist with active war.
    pub fn accord(&self, a: u32, b: u32) -> Option<Accord> {
        let (a, b) = (self.index(a)?, self.index(b)?);
        (a != b).then_some(self.accords[a][b])
    }
    /// Directional loss memory: grievance of village a against village b.
    pub fn grievance(&self, a: u32, b: u32) -> Option<u16> {
        let (a, b) = (self.index(a)?, self.index(b)?);
        (a != b).then_some(self.grievances[a][b])
    }
    pub fn accord_events(&self) -> impl DoubleEndedIterator<Item = &AccordEvent> {
        self.accord_events.iter()
    }
    fn accord_receipt(&mut self, a: u32, b: u32, kind: AccordEventKind, value: u64) {
        if self.accord_events.len() == MAX_ACCORD_EVENTS {
            self.accord_events.pop_front();
        }
        self.accord_events.push_back(AccordEvent {
            tick: self.tick,
            a,
            b,
            kind,
            value,
        });
    }

    /// Intervene on a specific live pair. Treaty changes immediately stop
    /// combat; timers advance only on the authoritative simulation clock.
    pub fn decree(&mut self, a: u32, b: u32, kind: Decree) -> Result<(), DecreeError> {
        let (a, b) = (
            self.index(a).ok_or(DecreeError::UnknownVillage)?,
            self.index(b).ok_or(DecreeError::UnknownVillage)?,
        );
        if a == b {
            return Err(DecreeError::SameVillage);
        }
        let (a, b) = (a.min(b), a.max(b));
        if self.towns[a].residents == 0 || self.towns[b].residents == 0 {
            return Err(DecreeError::EmptyVillage);
        }
        if self.last_decrees[a][b]
            .is_some_and(|last| self.tick.saturating_sub(last) < DECREE_COOLDOWN_TICKS)
        {
            return Err(DecreeError::CoolingDown);
        }
        let (next, event, value) = match (kind, self.accords[a][b]) {
            (Decree::Truce, Accord::Alliance)
            | (Decree::Alliance, Accord::Alliance)
            | (Decree::Dissolve, Accord::None | Accord::Truce { .. }) => {
                return Err(DecreeError::NoChange)
            }
            (Decree::Truce, _) => {
                let until_tick = self
                    .tick
                    .checked_add(TRUCE_TICKS)
                    .ok_or(DecreeError::TickOverflow)?;
                (
                    Accord::Truce { until_tick },
                    AccordEventKind::TruceDecreed,
                    until_tick,
                )
            }
            (Decree::Alliance, _) => (Accord::Alliance, AccordEventKind::AllianceDecreed, 0),
            (Decree::Dissolve, Accord::Alliance) => {
                (Accord::None, AccordEventKind::AllianceDissolved, 0)
            }
        };
        self.accords[a][b] = next;
        self.accords[b][a] = next;
        self.last_decrees[a][b] = Some(self.tick);
        self.last_decrees[b][a] = Some(self.tick);
        if self.relations[a][b] == Relation::War {
            if self.is_frontier() {
                self.remember(self.towns[a].id,self.towns[b].id, EventKind::Truce,0);
            }
            self.relations[a][b] = Relation::Neutral;
            self.relations[b][a] = Relation::Neutral;
            self.dispute_causes[a][b] = None;
            self.dispute_causes[b][a] = None;
        }
        self.accord_receipt(self.towns[a].id, self.towns[b].id, event, value);
        let leader = self.leader(self.towns[a].id).map_or(0, |l| l.worker_id);
        match event {
            AccordEventKind::AllianceDecreed => self.record_decision(
                self.towns[a].id,
                self.towns[b].id,
                CivicDecisionKind::SignedAlliance,
                leader,
                0,
            ),
            AccordEventKind::TruceDecreed => self.record_decision(
                self.towns[a].id,
                self.towns[b].id,
                CivicDecisionKind::SignedTruce,
                leader,
                value as u32,
            ),
            _ => {}
        }
        Ok(())
    }

    fn expire_accords(&mut self) {
        for a in 0..self.towns.len() {
            for b in a + 1..self.towns.len() {
                if matches!(self.accords[a][b],Accord::Truce{until_tick} if self.tick>=until_tick) {
                    self.accords[a][b] = Accord::None;
                    self.accords[b][a] = Accord::None;
                    self.accord_receipt(
                        self.towns[a].id,
                        self.towns[b].id,
                        AccordEventKind::TruceExpired,
                        0,
                    );
                }
            }
        }
    }

    fn allied_aid(
        &mut self,
        a: usize,
        b: usize,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) {
        let (l, r) = (self.towns[a], self.towns[b]);
        let needs = |t: Town| t.food < u16::from(t.residents) * 2;
        let has = |t: Town| t.food >= u16::from(t.residents) * 4 + 2;
        let donor = if needs(l) && has(r) {
            Some((b, a))
        } else if needs(r) && has(l) {
            Some((a, b))
        } else {
            None
        };
        if let Some((source, target)) = donor {
            if surveyed_route(l, r, terrain) {
                let donor = self.towns[source];
                let receiver = self.towns[target];
                // An established local leader can authorize one additional
                // real ration for an ally in an ongoing famine. The reserve
                // check and the existing legal route still govern delivery.
                let extra = receiver.hungry_ticks >= 16
                    && donor.food >= u16::from(donor.residents) * 4 + 3
                    && self.established_leader_at_home(donor);
                let aid = 2 + u16::from(extra);
                self.towns[source].food -= aid;
                self.towns[target].food += aid;
                self.accord_receipt(
                    donor.id,
                    receiver.id,
                    AccordEventKind::AlliedAid,
                    u64::from(aid),
                );
            }
        }
    }

    /// Launch a paid tidecraft from the source harbor to a receiving town.
    /// Both harbors are the towns' actual dry sites adjacent to deep water.
    pub fn launch_voyage(
        &mut self,
        origin_town: u32,
        destination_town: u32,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<(), VoyageError> {
        self.launch_tidecraft(
            origin_town,
            destination_town,
            VoyagePurpose::Migration,
            terrain,
        )
    }

    /// Board one existing resident on a paid route toward a currently hostile
    /// harbor. Landing never transfers allegiance, claims territory or deals damage.
    pub fn launch_raid(
        &mut self,
        origin_town: u32,
        destination_town: u32,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<(), VoyageError> {
        self.launch_tidecraft(origin_town, destination_town, VoyagePurpose::Raid, terrain)
    }

    /// Ship a single paid food parcel to a current ally; the crew comes home.
    pub fn launch_supply(
        &mut self,
        origin_town: u32,
        destination_town: u32,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<(), VoyageError> {
        self.launch_tidecraft(
            origin_town,
            destination_town,
            VoyagePurpose::Supply,
            terrain,
        )
    }

    /// Launch a paid naval siege against a hostile settlement over a real sea lane.
    /// Uses real wood, stone, and food, carries an existing resident, damages
    /// fortifications and defenders via native combat, and lawfully returns or falls.
    pub fn launch_siege(
        &mut self,
        origin_town: u32,
        destination_town: u32,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<(), VoyageError> {
        if self.ruleset != crate::Ruleset::V020 {
            return Err(VoyageError::IncompatibleTowns);
        }
        self.launch_tidecraft(
            origin_town,
            destination_town,
            VoyagePurpose::Siege,
            terrain,
        )
    }

    pub fn voyage_preview(
        &self,
        origin_town: u32,
        destination_town: u32,
        purpose: VoyagePurpose,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> VoyagePreview {
        let food_cost = purpose.food_cost();
        let food_required = self
            .index(origin_town)
            .map(|i| purpose.food_required(self.towns[i].residents));
        let (blocker, passenger, route_edges) =
            match self.plan_voyage(origin_town, destination_town, purpose, &terrain) {
                Ok(plan) => (
                    None,
                    Some(self.workers[plan.worker].id),
                    Some(plan.route.len().saturating_sub(1)),
                ),
                Err(error) => (Some(error), None, None),
            };
        VoyagePreview {
            blocker,
            wood_cost: purpose.wood_cost(),
            food_cost,
            food_required,
            passenger,
            route_edges,
        }
    }

    fn plan_voyage(
        &self,
        origin_town: u32,
        destination_town: u32,
        purpose: VoyagePurpose,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<VoyagePlan, VoyageError> {
        let from = self.index(origin_town).ok_or(VoyageError::MissingTown)?;
        let to = self
            .index(destination_town)
            .ok_or(VoyageError::MissingTown)?;
        let (origin, landing) = (self.towns[from], self.towns[to]);
        if from == to
            || (purpose == VoyagePurpose::Migration && !self.can_resettle(origin, landing))
            || origin.residents < 2
            || landing.residents == 0
        {
            return Err(VoyageError::IncompatibleTowns);
        }
        if matches!(purpose, VoyagePurpose::Raid | VoyagePurpose::Siege)
            && self.relations[from][to] != Relation::War
        {
            return Err(VoyageError::NotAtWar);
        }
        if purpose == VoyagePurpose::Supply && self.accords[from][to] != Accord::Alliance {
            return Err(VoyageError::NotAllied);
        }
        let cargo_food = purpose.cargo_food();
        if self.migration_port_busy(origin_town, destination_town)
            || self.land_caravans.ports_busy(origin_town, destination_town)
            || (!self.is_frontier() && self.voyages.len() >= MAX_VOYAGES)
            || self.voyages.iter().any(|v| {
                [v.origin, v.destination].contains(&origin_town)
                    || [v.origin, v.destination].contains(&destination_town)
            })
        {
            return Err(VoyageError::Busy);
        }
        if purpose == VoyagePurpose::Migration && self.population(landing.id) >= self.housing_capacity(landing.id) {
            return Err(VoyageError::NoBed);
        }
        if origin.wood < purpose.wood_cost()
            || origin.stone < purpose.stone_cost()
            || origin.food < purpose.food_required(origin.residents)
        {
            return Err(VoyageError::Supplies);
        }
        let traits = origin.culture.traits();
        let start = (origin.x, origin.y);
        let goal = (landing.x, landing.y);
        if ![
            (start, traits),
            (
                goal,
                if purpose == VoyagePurpose::Supply {
                    landing.culture.traits()
                } else {
                    traits
                },
            ),
        ]
        .into_iter()
        .all(|((x, y), harbor_traits)| terrain(x, y).is_some_and(|c| safe(&c, harbor_traits)))
        {
            return Err(VoyageError::Harbor);
        }
        let route = sea_route(self.side, start, goal, terrain).ok_or(VoyageError::NoSeaLane)?;
        let embark_reach = if self.ruleset == crate::Ruleset::V020 && purpose == VoyagePurpose::Siege
        {
            u32::from(origin.radius)
        } else {
            0
        };
        let worker = self
            .workers
            .iter()
            .position(|w| {
                w.town == origin_town
                    && (!self.is_frontier() || !self.leader(w.town).is_some_and(|l|l.worker_id==w.id))
                    && distance((w.x, w.y), start) <= embark_reach
                    && w.hp >= 70
                    && !self.is_hauling(w.id)
                    && !self.worker_away(w.id)
            })
            .ok_or(VoyageError::NoPassenger)?;
        Ok(VoyagePlan {
            from,
            worker,
            start,
            route,
            cargo_food,
        })
    }

    fn launch_tidecraft(
        &mut self,
        origin_town: u32,
        destination_town: u32,
        purpose: VoyagePurpose,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<(), VoyageError> {
        let VoyagePlan {
            from,
            worker,
            start,
            route,
            cargo_food,
        } = self.plan_voyage(origin_town, destination_town, purpose, &terrain)?;
        let worker = &mut self.workers[worker];
        worker.job = Job::Rest;
        let passenger = worker.id;
        self.towns[from].wood -= purpose.wood_cost();
        self.towns[from].stone -= purpose.stone_cost();
        self.towns[from].food -= purpose.food_cost();
        let voyage = Voyage {
            purpose,
            cargo_food,
            origin: origin_town,
            destination: destination_town,
            passenger,
            position: start,
            phase: VoyagePhase::Outbound,
            route,
            cursor: 0,
            blocked: 0,
        };
        self.maritime_receipt(&voyage, MaritimeKind::Launched, cargo_food);
        if purpose == VoyagePurpose::Siege {
            self.record_decision(
                origin_town,
                destination_town,
                CivicDecisionKind::DispatchedSiege,
                passenger,
                u32::from(SIEGE_WOOD + SIEGE_STONE),
            );
        }
        self.voyages.push(voyage);
        Ok(())
    }

    pub fn voyages(&self) -> &[Voyage] {
        &self.voyages
    }

    pub(crate) fn worker_migrating(&self, id: u32) -> bool {
        self.migration.worker_away(id)
    }

    pub(crate) fn worker_away(&self, id: u32) -> bool {
        self.worker_in_transit(id) || self.campaign_role(id).is_some()
    }

    pub(crate) fn worker_in_transit(&self, id: u32) -> bool {
        self.voyages.iter().any(|v| v.passenger == id)
            || self.land_caravans.crew_is_away(id)
            || self.migration.worker_away(id)
    }

    fn migration_charter(
        &self,
        town: u32,
        worker: u32,
        destination: Tile,
    ) -> Result<crate::migrant_route::Charter, MigrationError> {
        let source = self
            .index(town)
            .map(|index| self.towns[index])
            .ok_or(MigrationError::Sponsor)?;
        Ok(crate::migrant_route::Charter {
            source: town,
            worker,
            origin: (source.x, source.y),
            destination,
        })
    }

    pub(crate) fn council_home_step(
        &self,
        source: u32,
        worker: u32,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Option<Tile> {
        migrant_custody::rendezvous_step(self, source, worker, terrain)
    }

    pub(crate) fn can_launch_migration(
        &self,
        town: u32,
        worker: u32,
        destination: Tile,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<(), MigrationError> {
        let charter = self.migration_charter(town, worker, destination)?;
        self.migration.preflight(self, charter, terrain).map(|_| ())
    }

    pub(crate) fn launch_migration(
        &mut self,
        town: u32,
        worker: u32,
        destination: Tile,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<u32, MigrationError> {
        let charter = self.migration_charter(town, worker, destination)?;
        let mut owner = std::mem::take(&mut self.migration);
        let result = owner.admit(self, charter, terrain);
        self.migration = owner;
        result
    }

    pub fn migration_status(&self) -> Option<MigrationStatus> {
        self.migration.status(self)
    }

    pub fn expeditions(&self) -> impl Iterator<Item=MigrationStatus> + '_ {
        self.migration.all(self)
    }

    pub(crate) fn recall_migration(&mut self, id: u32) -> Result<(), MigrationError> {
        self.migration.recall(id)
    }

    fn migration_port_busy(&self, a: u32, b: u32) -> bool {
        self.migration.away_from(a).is_some() || self.migration.away_from(b).is_some()
    }

    pub(crate) fn has_migration_history(&self) -> bool {
        self.migration.has_history()
    }

    pub(crate) fn canonical_migration(&self) -> Option<Vec<u8>> {
        self.migration.canonical()
    }

    pub(crate) fn bridge_bank_ok(&self, town: u32, cell: &EntropyCell) -> bool {
        self.index(town).is_some_and(|i| {
            self.towns[i].residents > 0 && safe(cell, self.towns[i].culture.traits())
        })
    }

    pub(crate) fn try_pay_footbridge(&mut self, town: u32, banks: [(u16, u16); 2]) -> bool {
        let Some(i) = self.index(town) else {
            return false;
        };
        if self.towns[i].residents == 0
            || self.towns[i].wood < crate::FOOTBRIDGE_WOOD
            || !banks
                .into_iter()
                .any(|(x, y)| self.owner_at(x, y) == Some(town))
        {
            return false;
        }
        self.towns[i].wood -= crate::FOOTBRIDGE_WOOD;
        true
    }

    pub(crate) fn launch_bridged_caravan(
        &mut self,
        origin: u32,
        destination: u32,
        bridge_id: u32,
        bridges: &crate::footbridges::Footbridges,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<u32, CaravanError> {
        let bridge = bridges
            .bridges()
            .iter()
            .find(|b| b.id == bridge_id)
            .ok_or(CaravanError::NoRoute)?;
        let mid = bridge.spec.wet;
        let mut caravans = std::mem::take(&mut self.land_caravans);
        let result = caravans.launch_bridged(
            self,
            origin,
            destination,
            mid,
            terrain,
            |from, to, sample, traits| {
                (from == mid || to == mid) && bridges.allows(from, to, sample, |c| safe(c, traits))
            },
        );
        self.land_caravans = caravans;
        result
    }

    pub fn launch_caravan(
        &mut self,
        origin: u32,
        destination: u32,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
    ) -> Result<u32, CaravanError> {
        let mut caravans = std::mem::take(&mut self.land_caravans);
        let outcome = caravans.launch(self, origin, destination, terrain);
        self.land_caravans = caravans;
        outcome
    }

    pub fn cancel_caravan(&mut self, id: u32) -> bool {
        let mut caravans = std::mem::take(&mut self.land_caravans);
        let outcome = caravans.cancel(self, id);
        self.land_caravans = caravans;
        outcome
    }

    pub fn caravans(&self) -> &[Caravan] {
        self.land_caravans.active()
    }
    pub fn caravan_events(&self) -> impl DoubleEndedIterator<Item = &CaravanEvent> {
        self.land_caravans.events()
    }
    pub fn has_caravan_history(&self) -> bool {
        self.land_caravans.has_history()
    }

    pub fn maritime_events(&self) -> impl DoubleEndedIterator<Item = &MaritimeEvent> {
        self.maritime_events.iter()
    }

    fn maritime_receipt(&mut self, voyage: &Voyage, kind: MaritimeKind, cargo_food: u16) {
        if self.maritime_events.len() == MAX_MARITIME_EVENTS {
            self.maritime_events.pop_front();
        }
        self.maritime_events.push_back(MaritimeEvent {
            purpose: voyage.purpose,
            tick: self.tick,
            origin: voyage.origin,
            destination: voyage.destination,
            passenger: voyage.passenger,
            kind,
            cargo_food,
        });
    }

    fn finish_return(&mut self, v: &Voyage, from: usize) {
        if v.cargo_food > 0 {
            self.towns[from].food += v.cargo_food;
            self.maritime_receipt(v, MaritimeKind::Reclaimed, v.cargo_food);
        }
        self.maritime_receipt(v, MaritimeKind::Returned, 0);
    }

    fn step_voyages(&mut self, terrain: &impl Fn(u16, u16) -> Option<EntropyCell>) {
        let pantry=if self.is_frontier(){frontier::PANTRY}else{MAX_STOCK};
        for mut v in std::mem::take(&mut self.voyages) {
            let Some(worker) = self
                .workers
                .iter()
                .position(|w| w.id == v.passenger && w.hp > 0)
            else {
                // Existing active crew are excluded from land processes. Should
                // another rule remove one, leave a supply vessel/cargo in place.
                if v.purpose == VoyagePurpose::Supply {
                    if v.blocked == 0 {
                        self.maritime_receipt(&v, MaritimeKind::Blocked, v.cargo_food);
                    }
                    v.blocked = v.blocked.saturating_add(1);
                    self.voyages.push(v);
                }
                continue;
            };
            let from = v.origin as usize - 1;
            let to = v.destination as usize - 1;
            let traits = self.towns[from].culture.traits();
            let last = v.route.len() - 1;
            let live_partner = self.towns[to].residents > 0;
            let alliance = self.accords[from][to] == Accord::Alliance;
            if v.phase == VoyagePhase::Outbound
                && match v.purpose {
                    VoyagePurpose::Raid | VoyagePurpose::Siege => {
                        self.relations[from][to] != Relation::War || !live_partner
                    }
                    VoyagePurpose::Supply => !alliance || !live_partner,
                    VoyagePurpose::Migration => !self.can_resettle(self.towns[from], self.towns[to]),
                }
            {
                v.phase = VoyagePhase::Returning;
                self.maritime_receipt(&v, MaritimeKind::TurningBack, v.cargo_food);
            }
            let refund_fits = v.cargo_food == 0
                || (self.towns[from].residents > 0
                    && self.towns[from].food <= pantry - v.cargo_food);
            let next = match v.phase {
                VoyagePhase::Outbound => v.cursor + 1,
                VoyagePhase::Returning if v.cursor > 0 => v.cursor - 1,
                VoyagePhase::Returning => {
                    if v.purpose == VoyagePurpose::Supply
                        && (!refund_fits
                            || !terrain(v.position.0, v.position.1)
                                .is_some_and(|c| safe(&c, traits)))
                    {
                        if v.blocked == 0 {
                            self.maritime_receipt(&v, MaritimeKind::Blocked, v.cargo_food);
                        }
                        v.blocked = v.blocked.saturating_add(1);
                        self.voyages.push(v);
                    } else {
                        self.finish_return(&v, from);
                    }
                    continue;
                }
            };

            let harbor_traits = |cursor| {
                if v.purpose == VoyagePurpose::Supply && cursor == last {
                    self.towns[to].culture.traits()
                } else {
                    traits
                }
            };
            let compatible = |cursor: usize| {
                let p = v.route[cursor];
                terrain(p.0, p.1).is_some_and(|c| {
                    if cursor == 0 || (cursor == last && v.purpose == VoyagePurpose::Supply) {
                        safe(&c, harbor_traits(cursor))
                    } else if cursor == last {
                        safe(&c, traits)
                    } else {
                        navigable(&c)
                    }
                })
            };
            let may_land = match v.purpose {
                VoyagePurpose::Migration => {
                    live_partner && self.population(v.destination) < self.housing_capacity(v.destination)
                }
                VoyagePurpose::Raid | VoyagePurpose::Siege => {
                    live_partner && self.relations[from][to] == Relation::War
                }
                VoyagePurpose::Supply => {
                    live_partner && alliance && self.towns[to].food <= pantry - v.cargo_food
                }
            };
            if !compatible(v.cursor)
                || !compatible(next)
                || (next == last && !may_land)
                || (next == 0 && !refund_fits)
            {
                if v.blocked == 0 {
                    self.maritime_receipt(&v, MaritimeKind::Blocked, v.cargo_food);
                }
                v.blocked = v.blocked.saturating_add(1);
                if v.phase == VoyagePhase::Outbound && v.blocked >= 3 {
                    v.phase = VoyagePhase::Returning;
                    self.maritime_receipt(&v, MaritimeKind::TurningBack, v.cargo_food);
                }
                self.voyages.push(v);
                continue;
            }
            v.cursor = next;
            v.blocked = 0;
            v.position = v.route[next];
            (self.workers[worker].x, self.workers[worker].y) = v.position;
            if next == last {
                if v.purpose == VoyagePurpose::Supply {
                    self.towns[to].food += v.cargo_food;
                    self.maritime_receipt(&v, MaritimeKind::Delivered, v.cargo_food);
                    v.cargo_food = 0;
                    v.phase = VoyagePhase::Returning;
                    self.voyages.push(v);
                    continue;
                }
                if v.purpose == VoyagePurpose::Siege {
                    let attacker = self.workers[worker];
                    let attacker_traits = self.towns[from].culture.traits();
                    let dest_tile = (self.towns[to].x, self.towns[to].y);
                    let had_fort = self.fortified[to];
                    let siege_damage = attacker_traits.attack.saturating_mul(2).saturating_add(34);
                    if had_fort {
                        let before_hp = self.fort_hp[to];
                        let after_hp = before_hp.saturating_sub(siege_damage);
                        self.fort_hp[to] = after_hp;
                        let dealt = before_hp.saturating_sub(after_hp);
                        self.remember(v.origin, v.destination, EventKind::Strike, u32::from(dealt));
                        self.grievances[to][from] = self.grievances[to][from]
                            .saturating_add(dealt.min(24))
                            .min(MAX_GRIEVANCE);
                        if after_hp == 0 {
                            self.fortified[to] = false;
                            self.maritime_receipt(&v, MaritimeKind::FortBreached, 0);
                            self.record_decision(
                                v.origin,
                                v.destination,
                                CivicDecisionKind::FortBreached,
                                attacker.id,
                                u32::from(dealt),
                            );
                        }
                    }
                    // Lawful combat exchange with an actual defending resident at/near harbor.
                    if let Some(def_idx) = self.workers.iter().position(|w| {
                        w.town == v.destination
                            && w.hp > 0
                            && !self.worker_away(w.id)
                            && distance((w.x, w.y), dest_tile) <= 2
                    }) {
                        let defender = self.workers[def_idx];
                        let mut def_actor = Combatant::new(
                            defender.id,
                            defender.town as u8,
                            f32::from(defender.x),
                            f32::from(defender.y),
                            100.0,
                        );
                        def_actor.hp = f32::from(defender.hp);
                        let mut events = CombatEventBuffer::new(8);
                        let fort_cover = if had_fort && self.fortified[to] {
                            0.65
                        } else {
                            1.0
                        };
                        let _ = apply_strike_to_combatant(
                            attacker.id,
                            f32::from(attacker_traits.attack.saturating_mul(2)) * fort_cover,
                            0.0,
                            Element::Physical,
                            false,
                            0.0,
                            1.0,
                            0.0,
                            0.0,
                            None,
                            CriticalContext {
                                seed: self.seed,
                                tick: self.tick,
                                weak_point: false,
                                backstab: false,
                                counter_attack: false,
                                airborne_or_mounted: false,
                            },
                            &mut def_actor,
                            &mut events,
                            self.tick,
                        );
                        self.workers[def_idx].hp = def_actor.hp.max(0.0).round() as u16;
                        let def_taken = defender.hp.saturating_sub(self.workers[def_idx].hp);
                        if def_taken > 0 {
                            self.remember(
                                v.origin,
                                v.destination,
                                EventKind::Strike,
                                u32::from(def_taken),
                            );
                        }
                        if self.workers[def_idx].hp > 0 {
                            let def_attack = self.towns[to].culture.traits().attack;
                            let mut atk_actor = Combatant::new(
                                attacker.id,
                                attacker.town as u8,
                                f32::from(v.position.0),
                                f32::from(v.position.1),
                                100.0,
                            );
                            atk_actor.hp = f32::from(attacker.hp);
                            let mut def_events = CombatEventBuffer::new(8);
                            let counter_mult = if had_fort { 2.0 } else { 1.25 };
                            let _ = apply_strike_to_combatant(
                                defender.id,
                                f32::from(def_attack) * counter_mult,
                                0.0,
                                Element::Physical,
                                false,
                                0.0,
                                1.0,
                                0.0,
                                0.0,
                                None,
                                CriticalContext {
                                    seed: self.seed,
                                    tick: self.tick,
                                    weak_point: false,
                                    backstab: false,
                                    counter_attack: true,
                                    airborne_or_mounted: false,
                                },
                                &mut atk_actor,
                                &mut def_events,
                                self.tick,
                            );
                            self.workers[worker].hp = atk_actor.hp.max(0.0).round() as u16;
                        }
                    }
                    self.maritime_receipt(&v, MaritimeKind::Arrived, siege_damage);
                    if self.workers[worker].hp == 0 {
                        // Lawful loss: no replacement or refund. remove_lost() cleans up.
                        self.maritime_receipt(&v, MaritimeKind::Lost, 0);
                    } else {
                        // Surviving participant sails lawfully back to the origin dock.
                        v.phase = VoyagePhase::Returning;
                        self.voyages.push(v);
                    }
                    continue;
                }
                if v.purpose == VoyagePurpose::Migration {
                    self.workers[worker].town = v.destination;
                    self.change_population(from,false);
                    self.change_population(to,true);
                    if let Some(f) = &mut self.frontier {
                        let place = f.open_home(to).expect("migration requires an open bed");
                        f.move_in(v.passenger, place, self.tick, false);
                    }
                    if let Some(book) = &mut self.households {
                        book.remember(self.tick, v.destination, crate::kinship::FamilyChange::Landed {
                            resident: v.passenger,
                            from: v.origin,
                        });
                    }
                }
                // The raider can now take ordinary land CORTEX decisions.
                self.maritime_receipt(&v, MaritimeKind::Arrived, 0);
            } else if next == 0 {
                self.finish_return(&v, from);
            } else {
                self.voyages.push(v);
            }
        }
    }
    pub fn step(&mut self, tick: u64, terrain: impl Fn(u16, u16) -> Option<EntropyCell>) {
        self.step_measured(
            tick,
            terrain,
            |_| crate::industry::Equipment::default(),
            |_, _, _, units| units,
        );
    }

    /// Accept a bounded receipt from the crop registry, or leave stores untouched.
    pub fn try_credit_crop(&mut self, id: u32, food: u16) -> bool {
        if !(2..=8).contains(&food) {
            return false;
        }
        let Some(t) = self
            .towns
            .iter_mut()
            .find(|t| t.id == id && t.residents > 0)
        else {
            return false;
        };
        let Some(total) = t.food.checked_add(food) else {
            return false;
        };
        t.food = total;
        true
    }

    pub fn try_debit_industry(&mut self, id: u32, spent: crate::industry::Stores) -> bool {
        let Some(t) = self
            .towns
            .iter_mut()
            .find(|t| t.id == id && t.residents > 0)
        else {
            return false;
        };
        let reserve = 4 + u16::from(t.residents);
        if t.food < spent.food.saturating_add(reserve)
            || t.wood < spent.wood
            || t.stone < spent.stone
        {
            return false;
        }
        t.food -= spent.food;
        t.wood -= spent.wood;
        t.stone -= spent.stone;
        true
    }

    pub fn step_measured(
        &mut self,
        tick: u64,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        equipment: impl Fn(u32) -> crate::industry::Equipment,
        harvest: impl FnMut(u16, u16, Job, u16) -> u16,
    ) {
        self.step_measured_paths(tick, terrain, equipment, harvest, |_, _| {}, None);
    }

    pub(crate) fn step_measured_paths(
        &mut self,
        tick: u64,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        equipment: impl Fn(u32) -> crate::industry::Equipment,
        harvest: impl FnMut(u16, u16, Job, u16) -> u16,
        crossed: impl FnMut((u16, u16), (u16, u16)),
        bridge_paths: Option<BridgePermissions<'_>>,
    ) {
        self.step_with_farmhands(
            tick,
            terrain,
            equipment,
            harvest,
            crossed,
            bridge_paths,
            |_, _| None,
        );
    }

    /// App-owned, transient lookup of validated (town, worker) plot orders.
    /// Civilizations owns routing and work, not crop leases or order storage.
    // Keep the existing runtime's explicit independent terrain/bridge callbacks.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step_with_farmhands(
        &mut self,
        tick: u64,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        equipment: impl Fn(u32) -> crate::industry::Equipment,
        harvest: impl FnMut(u16, u16, Job, u16) -> u16,
        crossed: impl FnMut((u16, u16), (u16, u16)),
        bridge_paths: Option<BridgePermissions<'_>>,
        civic_order: impl Fn(u32, u32) -> Option<CivicWorkOrder>,
    ) -> Option<NeuralDigest> {
        self.step_with_districts(tick, None, terrain, equipment, harvest, crossed, bridge_paths, civic_order)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn step_with_districts(
        &mut self,
        tick: u64,
        districts: Option<&crate::dominion::Plan>,
        terrain: impl Fn(u16, u16) -> Option<EntropyCell>,
        equipment: impl Fn(u32) -> crate::industry::Equipment,
        mut harvest: impl FnMut(u16, u16, Job, u16) -> u16,
        crossed: impl FnMut((u16, u16), (u16, u16)),
        bridge_paths: Option<BridgePermissions<'_>>,
        civic_order: impl Fn(u32, u32) -> Option<CivicWorkOrder>,
    ) -> Option<NeuralDigest> {
        if tick <= self.tick {
            return None;
        }
        self.tick = tick;
        self.expire_accords();
        if self.is_frontier() {
            self.march_campaigns(&terrain);
        }
        let labor=self.plan_labor(&terrain);
        let mut walking = frontier::Walking::default();
        walking.contours = self.dominion_law().is_some();
        let mut reserved=Vec::new();
        if self.is_frontier(){
            // Keep space for the inbound parcel and for a full refund if a
            // crossing closes. Carriers can unload even at the harvest peak.
            reserved.resize(self.towns.len(),[0u16;3]);
            for cart in self.caravans(){
                let i=cart.origin as usize-1;
                reserved[i][Job::Fell as usize]=cart.parcel();
                reserved[i][Job::Quarry as usize]=cart.parcel();
                reserved[cart.destination as usize-1][Job::Fell as usize]=cart.parcel();
            }
            for lease in self.expeditions(){
                reserved[lease.town_id as usize-1]=[MIGRATION_FOOD,MIGRATION_WOOD,0];
            }
            for boat in self.voyages(){
                for port in [boat.origin,boat.destination]{
                    reserved[port as usize-1][0]=boat.cargo_food;
                }
            }
        }
        for i in 0..self.workers.len() {
            let worker = self.workers[i];
            if worker.hp == 0 || self.worker_away(worker.id) {
                if let Some(f) = &mut self.frontier {
                    f.assign(worker.id, None);
                }
                continue;
            }
            let t = self.towns[worker.town as usize - 1];
            let traits = t.culture.traits();
            let tile = (worker.x, worker.y);
            let cell = terrain(tile.0, tile.1).filter(|c| safe(c, traits));
            let vulnerable = cell.is_none();
            let observed = incident_near(tile, self.side, self.ruleset, self.is_frontier(), &terrain);
            if let Some((kind, point)) = observed {
                self.remember_incident(worker.id, kind, point);
            }
            let remembered = self
                .environment_memories(worker.id)
                .rev()
                .find(|m| {
                    tick.saturating_sub(m.tick) <= CAUTION_TICKS
                        && distance(tile, (m.x, m.y)) <= CAUTION_RADIUS
                })
                .map(|m| (m.x, m.y));
            let caution = observed.map(|(_, p)| p).or(remembered);

            if vulnerable {
                self.workers[i].hp = worker.hp.saturating_sub(8);
            }
            let hauling = self.is_hauling(worker.id);
            let order = if caution.is_none() && !vulnerable && !hauling {
                civic_order(worker.town, worker.id)
            } else {
                None
            };
            let duty=if order.is_none() && caution.is_none() && !vulnerable {
                labor.get(i).copied().flatten()
            }else{None};
            if let Some(f) = &mut self.frontier {
                f.assign(worker.id, duty);
            }
            let rival=if duty.is_some(){None}else{
                self.towns.iter().filter(|other| {
                    other.residents != 0 && self.relation(worker.town, other.id) == Some(Relation::War)
                }).min_by_key(|o| (distance(tile, (o.x, o.y)), o.id)).copied()
            };
            let home = (t.x, t.y);
            let at_plot = matches!(order, Some(CivicWorkOrder::Farmhand(target)) if target==tile);
            let to_plot = match order {
                Some(CivicWorkOrder::Farmhand(target)) => {
                    farm_step(self.side, home, tile, target, traits, &terrain)
                }
                _ => None,
            };
            let to_council = if matches!(order, Some(CivicWorkOrder::CouncilRendezvous)) {
                self.council_home_step(worker.town, worker.id, &terrain)
            } else {
                None
            };
            let need = t.food < u16::from(t.residents) * 6 + 8;
            let v020 = self.ruleset == crate::Ruleset::V020;
            let food_has_room = !v020 || t.food < MAX_STOCK.saturating_sub(64);
            let mask = if let Some(task)=duty {
                let mut allowed=[false;5];
                allowed[task.work(tile) as usize]=true;
                allowed
            } else if at_plot {
                // A cultivated plot is itself a Forage site. No ordinary FOOD
                // is minted: harvest_real still checks actual ground, while
                // World::step_crops separately checks the mature owned plot.
                [true, false, false, false, true]
            } else if caution.is_some() {
                [false, false, false, false, true]
            } else {
                [
                    (need || food_has_room) && cell.as_ref().is_some_and(food),
                    (!v020 || t.wood < MAX_STOCK) && !need && cell.as_ref().is_some_and(wood),
                    (!v020 || t.stone < MAX_STOCK) && !need && cell.as_ref().is_some_and(stone),
                    !need && rival.is_some() && !vulnerable,
                    true,
                ]
            };
            let inputs = [
                f32::from(t.food.min(64)) / 64.0,
                f32::from(t.wood.min(32)) / 32.0,
                f32::from(t.stone.min(32)) / 32.0,
                f32::from(worker.hp) / 100.0,
                f32::from(u8::from(mask[0])),
                f32::from(u8::from(mask[1])),
                f32::from(u8::from(mask[2])),
                if caution.is_some() {
                    -1.0
                } else {
                    f32::from(u8::from(mask[3]))
                },
            ];
            let inferred = self
                .cortex
                .observe_snapshot(worker.brain, &inputs)
                .ok()
                .and_then(|_| self.cortex.infer_action(worker.brain, &mask).ok())
                .unwrap_or(4);
            let (goal_w, goal_s) = if v020 {
                let (hw, hs) = t.culture.house_recipe_for(t.houses);
                (hw.max(12), hs.max(16))
            } else {
                (0, 0)
            };
            let need_wood = v020 && !need && t.wood < goal_w;
            let need_stone = v020 && !need && t.stone < goal_s;
            let action = if let Some(task)=duty {
                task.work(tile)
            } else if (need || at_plot) && mask[0] {
                Job::Forage
            } else if need_wood && mask[1] {
                Job::Fell
            } else if need_stone && mask[2] {
                Job::Quarry
            } else {
                match inferred {
                    0 => Job::Forage,
                    1 => Job::Fell,
                    2 => Job::Quarry,
                    3 => Job::Patrol,
                    _ => Job::Rest,
                }
            };
            self.workers[i].job = action;
            let town = &mut self.towns[worker.town as usize - 1];
            let e = equipment(worker.town);
            let district = self.frontier.is_some();
            let incoming = self.frontier.as_ref().map_or(0, |f| f.incoming(t.id, action)
                .saturating_add(reserved[t.id as usize-1].get(action as usize).copied().unwrap_or(0)));
            let q = |base, scale, stock: u16| {
                let units = crate::industry::Equipment::apply(base, scale);
                // A return trip carries a bundle, still debited from this tile.
                let load = if district { units.saturating_mul(3) } else { units };
                let limit = if district && action == Job::Forage { frontier::PANTRY } else { MAX_STOCK };
                load.min(limit.saturating_sub(stock).saturating_sub(incoming))
            };
            let yield_ = match action {
                Job::Forage if duty.and_then(|d|d.field).is_some() => {
                    let index = duty.unwrap().field.unwrap();
                    let room = frontier::PANTRY.saturating_sub(town.food).saturating_sub(incoming);
                    let units = if self.heritage.is_none() {
                        8
                    } else {
                        let field = self.fields()[index];
                        let moisture = terrain(tile.0, tile.1).map_or(0, |c| c.soil_moisture_mu);
                        self.field_crop(field).yield_at(moisture)
                    };
                    self.frontier.as_mut().unwrap().harvest_field(index, tick, room, units)
                }
                Job::Forage => {
                    let amount = q(traits.food_yield, e.food_permille, town.food);
                    let delivered = harvest(tile.0, tile.1, action, amount).min(amount);
                    if !district { town.food += delivered; }
                    delivered
                }
                Job::Fell => {
                    let amount = q(traits.wood_yield, e.wood_permille, town.wood);
                    let delivered = harvest(tile.0, tile.1, action, amount).min(amount);
                    if !district { town.wood += delivered; }
                    delivered
                }
                Job::Quarry => {
                    let amount = q(traits.stone_yield, e.stone_permille, town.stone);
                    let delivered = harvest(tile.0, tile.1, action, amount).min(amount);
                    if !district { town.stone += delivered; }
                    delivered
                }
                _ => 0,
            };
            if yield_ > 0 {
                if let Some(f) = &mut self.frontier {
                    f.collect(worker, t, action, yield_, &terrain);
                }
            }
            let _ = self.memory.push_working(
                u64::from(worker.id),
                WorkingEntry {
                    tick,
                    goal_id: u16::from(action as u8),
                    priority: if vulnerable || need { 8 } else { 3 },
                    signal: f32::from(yield_) / 4.0,
                },
            );
            // Wander only along current legal cardinal cells, or approach a
            // real enemy settlement if this worker chose to patrol.
            let shelter_here = caution.is_some() && tile == home && !vulnerable;
            if let Some(task)=duty {
                if let Some((x,y))=walking.move_to(self.side,t,tile,task.target,&terrain){
                    self.workers[i].x=x;
                    self.workers[i].y=y;
                }
            } else if district && (caution.is_some() || vulnerable) && !shelter_here {
                // A straight greedy retreat can bounce between the same two
                // riverbank tiles. A laden worker can also shelter at the
                // assigned store if it remains safe.
                let goal = labor[i].filter(|_| hauling).map_or(home, |a| a.target);
                let safe_route = |x,y| if Some((x,y)) == caution { None } else { terrain(x,y) };
                if let Some((x,y)) = walking.move_to(self.side,t,tile,goal,&safe_route) {
                    self.workers[i].x = x;
                    self.workers[i].y = y;
                }
            } else if let Some((x, y)) = to_plot.or(to_council) {
                self.workers[i].x = x;
                self.workers[i].y = y;
            } else if !at_plot
                && !shelter_here
                && (caution.is_some()
                    || vulnerable
                    || action == Job::Patrol
                    || (tick + u64::from(worker.id)) % 3 == 0)
            {
                let goal = if caution.is_some() || vulnerable {
                    Some(home)
                } else if action == Job::Patrol {
                    rival.map(|r| (r.x, r.y))
                } else {
                    None
                };
                let mut best = None;
                for (n, (dx, dy)) in [(1i16, 0i16), (0, 1), (-1, 0), (0, -1)]
                    .into_iter()
                    .enumerate()
                {
                    let (Some(x), Some(y)) =
                        (tile.0.checked_add_signed(dx), tile.1.checked_add_signed(dy))
                    else {
                        continue;
                    };
                    if x >= self.side
                        || y >= self.side
                        || !terrain(x, y).is_some_and(|c| safe(&c, traits))
                    {
                        continue;
                    }
                    if goal.is_none() && distance((x, y), (t.x, t.y)) > u32::from(t.radius) {
                        continue;
                    }
                    // A freshly observed or recently remembered incident
                    // must not become the committed safety destination.
                    if caution == Some((x, y)) {
                        continue;
                    }

                    let chunk = ChunkCoord::from_cell(i32::from(x), i32::from(y));
                    let rank = if let Some(g) = goal {
                        u64::from(distance((x, y), g))
                    } else {
                        (n as u64 + tick + u64::from(worker.id) + u64::from(x) + u64::from(y)) % 9
                    };
                    // HYPERION chunk addresses resolve equivalent movement
                    // scores deterministically across region boundaries.
                    let key = (rank, chunk.x, chunk.y, x, y);
                    if best.map_or(true, |prior| key < prior) {
                        best = Some(key);
                    }
                }
                if let Some((_, _, _, x, y)) = best {
                    self.workers[i].x = x;
                    self.workers[i].y = y;
                }
            }
            if let Some(f)=&mut self.frontier {
                let moved=self.workers[i];
                if self.heritage.is_none() || duty.is_some_and(|d| d.connects_sites()) {
                    f.walk(t.id,tile,(moved.x,moved.y));
                }
                f.unload(moved, &mut self.towns[t.id as usize - 1], &terrain);
            }
            if caution.is_some() {
                let w = self.workers[i];
                let reached_safe = terrain(w.x, w.y).is_some_and(|c| safe(&c, traits));
                let reward = if reached_safe { 0.20 } else { -0.25 };
                // Under the safety mask CORTEX exposes only rest (action 4),
                // then the host may make that a validated shelter move.
                let _ = self
                    .cortex
                    .record_outcome(worker.brain, Job::Rest as usize, reward, tick);
            }
        }
        self.step_voyages(&terrain);
        self.step_construction(&terrain);
        if tick % 8 == 0 {
            self.diplomacy(&terrain);
            self.feed_and_expand(&terrain, districts);
        }
        if self.land_caravans.has_history() {
            let mut caravans = std::mem::take(&mut self.land_caravans);
            if let Some((bridges, choices)) = bridge_paths {
                caravans.step_with_crossings(
                    self,
                    &terrain,
                    crossed,
                    |caravan, from, to, sample, traits| {
                        choices
                            .get(&caravan)
                            .and_then(|id| bridges.bridges().iter().find(|v| v.id == *id))
                            .is_some_and(|bridge| {
                                let mid = bridge.spec.wet;
                                (from == mid || to == mid)
                                    && bridges.allows(from, to, sample, |c| safe(c, traits))
                            })
                    },
                );
            } else {
                caravans.step(self, &terrain, crossed);
            }
            self.land_caravans = caravans;
        }
        if tick % 3 == 0 {
            self.fight(&terrain);
        }
        self.remove_lost();
        // Other native work, ports, combat and feeding saw the occupied lease.
        // Temporarily detach only for its one checked native movement or handoff.
        if self.migration.active().is_some() {
            let mut owner = std::mem::take(&mut self.migration);
            owner.step_total(self, &terrain, districts);
            self.migration = owner;
        }
        for index in 0..self.towns.len() {
            self.update_leader(index);
        }
        if self.flight_history.rows().next_back().copied() != self.flight.latest() {
            self.flight_history =
                civic_history_checkpoint::FlightHistory::from_latest(self.flight.latest());
        }
        let brains = self.neural_digest();
        let observation = FlightRecord {
            tick,
            state_hash: self.hash_from_brains(&brains),
            entities: self.workers.len() as u32,
            sim_us: 0,
        };
        self.flight.record(observation);
        self.flight_history.push(observation);
        Some(brains)
    }

    fn step_construction(&mut self, terrain: &impl Fn(u16, u16) -> Option<EntropyCell>) {
        if self.is_frontier() {
            self.construct_districts(terrain);
            return;
        }
        if self.ruleset != crate::Ruleset::V020 {
            return;
        }
        for i in 0..self.towns.len() {
            let Some(mut site) = self.construction[i] else {
                continue;
            };
            let t = self.towns[i];
            if t.residents == 0 {
                self.construction[i] = None;
                continue;
            }
            if !terrain(t.x, t.y).is_some_and(|c| safe(&c, t.culture.traits())) {
                continue;
            }
            let builder = self.workers.iter().find(|w| {
                w.town == t.id
                    && w.hp > 0
                    && !self.worker_away(w.id)
                    && distance((w.x, w.y), (t.x, t.y)) <= u32::from(t.radius)
            });
            let Some(builder_id) = builder.map(|w| w.id) else {
                continue;
            };
            site.progress = site.progress.saturating_add(1);
            if site.progress >= site.required {
                self.construction[i] = None;
                if self.towns[i].houses < 4 {
                    self.towns[i].houses = self.towns[i].houses.max(site.target_houses);
                    self.towns[i].radius = self.towns[i].radius.saturating_add(1);
                    self.remember(t.id, 0, EventKind::House, u32::from(self.towns[i].houses));
                    self.record_decision(
                        t.id,
                        0,
                        CivicDecisionKind::CompletedHouse,
                        builder_id,
                        u32::from(self.towns[i].houses),
                    );
                }
            } else {
                self.construction[i] = Some(site);
            }
        }
    }

    fn diplomacy(&mut self, terrain: &impl Fn(u16, u16) -> Option<EntropyCell>) {
        const RETALIATION_WINDOW_TICKS: u64 = 24;
        let v020 = self.ruleset == crate::Ruleset::V020;
        let frontier = self.is_frontier();
        if frontier { self.observe_contacts(); }
        for a in 0..self.towns.len() {
            for b in a + 1..self.towns.len() {
                let (l, r) = (self.towns[a], self.towns[b]);
                if l.residents == 0 || r.residents == 0 || (if frontier {
                    !self.knows(l.id,r.id)
                } else {distance((l.x, l.y), (r.x, r.y)) > 14}) {
                    continue;
                }
                let accord = self.accords[a][b];
                // Real contested border pressure (v0.2.0 ruleset only): unallied
                // patrolling workers trespassing inside a rival's territory accumulate grievance.
                if v020 && !frontier
                    && accord == Accord::None
                    && l.culture != r.culture
                    && distance((l.x, l.y), (r.x, r.y)) <= u32::from(l.radius) + u32::from(r.radius) + 1
                {
                    let a_encroach = self.workers.iter().any(|w| {
                        w.town == l.id
                            && w.hp > 0
                            && w.job == Job::Patrol
                            && !self.worker_away(w.id)
                            && distance((w.x, w.y), (r.x, r.y)) <= u32::from(r.radius)
                    });
                    let b_encroach = self.workers.iter().any(|w| {
                        w.town == r.id
                            && w.hp > 0
                            && w.job == Job::Patrol
                            && !self.worker_away(w.id)
                            && distance((w.x, w.y), (l.x, l.y)) <= u32::from(l.radius)
                    });
                    if a_encroach {
                        self.grievances[b][a] = self.grievances[b][a].saturating_add(4).min(MAX_GRIEVANCE);
                    }
                    if b_encroach {
                        self.grievances[a][b] = self.grievances[a][b].saturating_add(4).min(MAX_GRIEVANCE);
                    }
                }
                let resources = |t: Town| t.food >= u16::from(t.residents) * 4;
                let war = self.relations[a][b] == Relation::War;
                let pair_match = |p1: u32, p2: u32, x: u32, y: u32| {
                    (p1 == x && p2 == y) || (p1 == y && p2 == x)
                };
                let tension = |own: Town, other: Town, grievance: u16| {
                    let p = own.culture.territorial_pressure();
                    let contact = distance((own.x, own.y), (other.x, other.y))
                        <= u32::from(own.radius) + u32::from(other.radius) + u32::from(p.outer_contact);
                    if !contact {
                        return None;
                    }
                    if own.hungry_ticks >= p.hunger_trigger && own.culture != other.culture {
                        Some(DisputeCause::SupplyShortage)
                    } else if grievance >= p.grievance_trigger {
                        let recent_strike = v020
                            && self.events.iter().rev().any(|e| {
                                if e.kind != EventKind::Strike
                                    || !pair_match(e.town, e.other, own.id, other.id)
                                    || self.tick.saturating_sub(e.tick) > RETALIATION_WINDOW_TICKS
                                {
                                    return false;
                                }
                                let cleared_by_event = self.events.iter().any(|t| {
                                    t.kind == EventKind::Truce
                                        && t.tick >= e.tick
                                        && pair_match(t.town, t.other, own.id, other.id)
                                });
                                let cleared_by_accord = self.accord_events.iter().any(|ae| {
                                    matches!(
                                        ae.kind,
                                        AccordEventKind::TruceDecreed
                                            | AccordEventKind::AllianceDecreed
                                    ) && ae.tick >= e.tick
                                        && pair_match(ae.a, ae.b, own.id, other.id)
                                });
                                !cleared_by_event && !cleared_by_accord
                            });
                        Some(if recent_strike {
                            DisputeCause::RaidRetaliation
                        } else {
                            DisputeCause::ContestedBorder
                        })
                    } else {
                        None
                    }
                };
                let mut actors=(l.id,r.id);
                let clash = if frontier {
                    if !war && accord == Accord::None && !self.peaceful(){
                        self.consider_muster(a,b,terrain).map(|(origin,target,cause)|{
                            actors=(origin,target);
                            cause
                        })
                    }else{None}
                } else { tension(l, r, self.grievances[a][b])
                    .or_else(|| tension(r, l, self.grievances[b][a])) };
                let next = if frontier && war || accord == Accord::None && clash.is_some() {
                    Relation::War
                } else if resources(l) && resources(r) {
                    Relation::Trade
                } else if war && accord == Accord::None {
                    Relation::War
                } else {
                    Relation::Neutral
                };
                if next != self.relations[a][b] {
                    self.relations[a][b] = next;
                    self.relations[b][a] = next;
                    if next == Relation::War {
                        if v020 {
                            let cause = clash.unwrap_or(DisputeCause::ContestedBorder);
                            self.dispute_causes[a][b] = Some(cause);
                            self.dispute_causes[b][a] = Some(cause);
                            self.remember(actors.0, actors.1, EventKind::War, cause as u32);
                            let leader = self.leader(actors.0).map_or(0, |ld| ld.worker_id);
                            self.record_decision(
                                actors.0,
                                actors.1,
                                CivicDecisionKind::DeclaredDispute,
                                leader,
                                cause as u32,
                            );
                        } else {
                            self.remember(l.id, r.id, EventKind::War, 0);
                        }
                    }
                    if war && next != Relation::War {
                        self.dispute_causes[a][b] = None;
                        self.dispute_causes[b][a] = None;
                        self.remember(l.id, r.id, EventKind::Truce, 0);
                    }
                }
                if next != Relation::War {
                    self.grievances[a][b] = self.grievances[a][b].saturating_sub(1);
                    self.grievances[b][a] = self.grievances[b][a].saturating_sub(1);
                }
                // Frontier exchanges require the paid carrier to reach the
                // receiver. Legacy journals retain the original local barter.
                if frontier || self.land_caravans.pair_active(l.id, r.id) {
                    continue;
                }
                if accord == Accord::Alliance {
                    self.allied_aid(a, b, terrain);
                }
                if next == Relation::Trade && surveyed_route(l, r, terrain) {
                    // Exchange on real paid stock; no free cargo or negative reserves.
                    // On v0.2.0 rules, keep a local surplus floor so trade never drains
                    // wood or stone below house/fort/siege thresholds.
                    let trade_floor: u16 = if v020 { 12 } else { 0 };
                    let pair = if l.wood >= trade_floor
                        && r.stone >= trade_floor
                        && l.wood >= r.wood + 4
                        && r.stone >= l.stone + 4
                    {
                        Some((a, b))
                    } else if r.wood >= trade_floor
                        && l.stone >= trade_floor
                        && r.wood >= l.wood + 4
                        && l.stone >= r.stone + 4
                    {
                        Some((b, a))
                    } else {
                        None
                    };
                    if let Some((s, t)) = pair {
                        self.towns[s].wood -= 2;
                        self.towns[t].wood += 2;
                        self.towns[t].stone -= 2;
                        self.towns[s].stone += 2;
                        self.remember(self.towns[s].id, self.towns[t].id, EventKind::Trade, 4);
                    }
                }
            }
        }
    }

    fn feed_and_expand(
        &mut self,
        terrain: &impl Fn(u16, u16) -> Option<EntropyCell>,
        districts: Option<&crate::dominion::Plan>,
    ) {
        for i in 0..self.towns.len() {
            let t = self.towns[i];
            if t.residents == 0 {
                continue;
            }
            let reserved = u8::from(
                self.voyages
                    .iter()
                    .any(|v| v.destination == t.id && v.purpose == VoyagePurpose::Migration),
            );
            let away = self
                .voyages
                .iter()
                .find(|v| v.origin == t.id)
                .map(|v| v.passenger)
                .or_else(|| self.land_caravans.away_from(t.id))
                .or_else(|| self.migration.away_from(t.id));
            let population = self.population(t.id).min(u16::MAX as usize) as u16;
            let mouths = population.saturating_sub(u16::from(away.is_some()));
            if t.food < mouths {
                self.towns[i].food = 0;
                self.towns[i].hungry_ticks = t.hungry_ticks.saturating_add(8);
                if self.towns[i].hungry_ticks >= 16 {
                    for worker in self
                        .workers
                        .iter_mut()
                        .filter(|w| w.town == t.id && Some(w.id) != away)
                    {
                        worker.hp = worker.hp.saturating_sub(12);
                    }
                }
                continue;
            }
            self.towns[i].food -= mouths;
            self.towns[i].hungry_ticks = 0;
            if !terrain(t.x, t.y).is_some_and(|c| safe(&c, t.culture.traits())) {
                continue;
            }
            if self.is_frontier() {
                self.develop(i,reserved,terrain,districts);
                continue;
            }
            let (need_wood, need_stone) = if self.ruleset == crate::Ruleset::V020 {
                t.culture.house_recipe_for(t.houses)
            } else {
                (12, 8)
            };
            if t.houses < 4
                && self.construction[i].is_none()
                && t.wood >= need_wood
                && t.stone >= need_stone
                && t.residents >= t.houses * 4 - 1
            {
                self.towns[i].wood -= need_wood;
                self.towns[i].stone -= need_stone;
                if self.ruleset != crate::Ruleset::V020 || t.houses == 1 {
                    self.towns[i].houses += 1;
                    self.towns[i].radius = self.towns[i].radius.saturating_add(1);
                    self.remember(t.id, 0, EventKind::House, u32::from(self.towns[i].houses));
                    if self.ruleset == crate::Ruleset::V020 {
                        let leader = self.leader(t.id).map_or(0, |l| l.worker_id);
                        self.record_decision(
                            t.id,
                            0,
                            CivicDecisionKind::CompletedHouse,
                            leader,
                            u32::from(self.towns[i].houses),
                        );
                    }
                } else {
                    let target_houses = t.houses + 1;
                    self.construction[i] = Some(ConstructionSite {
                        target_houses,
                        progress: 0,
                        required: ConstructionSite::REQUIRED_WORK,
                        wood_paid: need_wood,
                        stone_paid: need_stone,
                    });
                    let leader = self.leader(t.id).map_or(0, |l| l.worker_id);
                    self.record_decision(
                        t.id,
                        0,
                        CivicDecisionKind::CommissionedBuild,
                        leader,
                        u32::from(target_houses),
                    );
                }
            }
            if t.residents + reserved < self.towns[i].houses * 4
                && self.towns[i].food >= population * 4 + 8
            {
                if let Some(id) = self.add_worker(t.id, t.culture, (t.x, t.y)) {
                    self.towns[i].food -= 8;
                    self.towns[i].residents += 1;
                    if let Some(mut book) = self.households.take() {
                        book.welcome(self, id, t.id, self.tick);
                        self.households = Some(book);
                    }
                    self.remember(t.id, 0, EventKind::Birth, id);
                }
            }
        }
    }

    fn fight(&mut self, terrain: &impl Fn(u16, u16) -> Option<EntropyCell>) {
        let frontier=self.is_frontier();
        let mut by_tile = std::collections::BTreeMap::<Tile,Vec<usize>>::new();
        if frontier {
            if self.campaigns().is_empty() {return;}
            for (i,w) in self.workers.iter().enumerate() {
                if w.hp>0 && !self.worker_in_transit(w.id){
                    by_tile.entry((w.x,w.y)).or_default().push(i);
                }
            }
        }
        for i in 0..self.workers.len() {
            let a = self.workers[i];
            if a.hp == 0 || a.job != Job::Patrol || self.worker_in_transit(a.id) {
                continue;
            }
            let l = self.towns[a.town as usize - 1];
            let viable = |b:&Worker| {
                b.hp != 0
                    && !self.worker_in_transit(b.id)
                    && self.relation(a.town, b.town) == Some(Relation::War)
                    && distance((a.x, a.y), (b.x, b.y)) <= 1
                    && terrain(b.x, b.y).is_some_and(|cell| safe(&cell, l.culture.traits()))
            };
            let victim = if frontier {
                [(0,0),(1,0),(0,1),(-1,0),(0,-1)].into_iter().filter_map(|(dx,dy)|
                    by_tile.get(&(a.x.checked_add_signed(dx)?,a.y.checked_add_signed(dy)?)))
                    .flatten().copied().filter(|&j|viable(&self.workers[j]))
                    .min_by_key(|&j|(self.workers[j].job!=Job::Patrol,j))
            }else{self.workers.iter().position(viable)};
            let Some(j) = victim else {
                continue;
            };
            let b = self.workers[j];
            let mut defender =
                Combatant::new(b.id, b.town as u8, f32::from(b.x), f32::from(b.y), 100.0);
            defender.hp = f32::from(b.hp);
            let mut events = CombatEventBuffer::new(12);
            let shelter = if self.protected_contact(b, terrain) {
                0.5
            } else {
                1.0
            };
            let _ = apply_strike_to_combatant(
                a.id,
                f32::from(l.culture.traits().attack) * shelter,
                0.0,
                Element::Physical,
                false,
                0.0,
                1.0,
                0.0,
                0.0,
                None,
                CriticalContext {
                    seed: self.seed,
                    tick: self.tick,
                    weak_point: false,
                    backstab: false,
                    counter_attack: false,
                    airborne_or_mounted: false,
                },
                &mut defender,
                &mut events,
                self.tick,
            );
            self.workers[j].hp = defender.hp.max(0.0).round() as u16;
            let damage = b.hp.saturating_sub(self.workers[j].hp);
            if damage > 0 {
                if frontier {
                    for army in &mut self.councils.armies {
                        if (army.origin==a.town && army.target==b.town) || (army.origin==b.town && army.target==a.town){
                            army.first_contact.get_or_insert(self.tick);
                        }
                    }
                }
                let (target, attacker) = (b.town as usize - 1, a.town as usize - 1);
                self.grievances[target][attacker] =
                    (self.grievances[target][attacker] + damage).min(MAX_GRIEVANCE);
                self.remember(a.town, b.town, EventKind::Strike, u32::from(damage));
            }
        }
    }

    fn remove_lost(&mut self) {
        let lost: Vec<_> = self.workers.iter().filter(|w| w.hp == 0).copied().collect();
        self.workers.retain(|w| w.hp != 0);
        for w in lost {
            if let Some(h) = &mut self.heritage {
                h.people.remove(&w.id);
            }
            if let Some(f) = &mut self.frontier {
                f.lost(w);
            }
            self.change_population(w.town as usize - 1,false);
            if self.cortex.destroy_agent(w.brain).is_ok() {
                self.slot_history.released(w.brain);
            }
            if let Some(book) = &mut self.households {
                book.loss(w.id, w.town, self.tick);
            }
            self.remember(w.town, 0, EventKind::Lost, w.id);
        }
    }

    fn neural_digest(&self) -> NeuralDigest {
        NeuralDigest {
            tick: self.tick,
            next_id: self.next_id,
            live: self.cortex.live_agents(),
            cortex: self.cortex.state_hash(),
            memory: self.memory.state_hash(),
        }
    }

    /// After the flight record, the rest of World::advance can hire
    /// settlers or lose defenders. Neither the decision loop nor memory
    /// recording runs again before the world digest. Recompute on any
    /// change to the roster, including equal numbers gained and lost.
    pub(crate) fn finish_step_hash(&self, previous: Option<NeuralDigest>) -> u64 {
        if let Some(d) = previous {
            if d.tick == self.tick && d.next_id == self.next_id && d.live == self.cortex.live_agents() {
                debug_assert_eq!(d, self.neural_digest());
                return self.hash_from_brains(&d);
            }
        }
        self.state_hash()
    }

    pub fn state_hash(&self) -> u64 {
        self.hash_from_brains(&self.neural_digest())
    }

    fn hash_from_brains(&self, d: &NeuralDigest) -> u64 {
        let mut h = self.seed ^ self.tick ^ d.cortex;
        let mut mix = |v: u64| {
            h = (h ^ v).wrapping_mul(0x1000_0000_01b3);
        };
        mix(d.memory);
        if let Some(f)=&self.frontier {
            if let Some(h) = &self.heritage {
                h.hash(&mut mix);
            }
            self.councils.hash(&mut mix);
            f.hash(&mut mix);
        }
        // Native hash covers episode timing, type and valence but not cell
        // coordinates. Include the payload that changes routing decisions.
        for (&id, agent) in self.memory.iter() {
            for event in agent
                .episodic
                .iter()
                .filter_map(EnvironmentalMemory::from_episode)
            {
                mix(id);
                mix(event.x.into());
                mix(event.y.into());
            }
        }

        mix(u64::from(self.next_id));
        for t in &self.towns {
            for value in [
                t.id,
                t.culture as u32,
                t.x.into(),
                t.y.into(),
                t.food.into(),
                t.wood.into(),
                t.stone.into(),
                t.residents.into(),
                t.houses.into(),
                t.radius.into(),
                t.hungry_ticks.into(),
            ] {
                mix(value.into());
            }
        }
        for (i, &fortified) in self.fortified.iter().enumerate() {
            if fortified {
                mix(0x464f5254);
                mix(i as u64);
                if self.fort_hp[i] != FORT_MAX_HP {
                    mix(u64::from(self.fort_hp[i]));
                }
            }
        }
        for (i, site) in self.construction.iter().enumerate() {
            if let Some(site) = site {
                mix(0x434f4e53);
                mix(i as u64);
                mix(u64::from(site.target_houses));
                mix(u64::from(site.progress));
                mix(u64::from(site.wood_paid));
                mix(u64::from(site.stone_paid));
            }
        }
        for (i, leader) in self.leaders.iter().enumerate() {
            if let Some(leader) = leader {
                mix(0x4c454144);
                mix(i as u64);
                mix(leader.worker_id.into());
                mix(leader.since_tick);
            }
        }
        for e in &self.leadership_events {
            mix(e.tick);
            mix(e.town.into());
            mix(e.previous.unwrap_or(0).into());
            mix(e.next.unwrap_or(0).into());
        }
        for w in &self.workers {
            for value in [
                w.id,
                w.town,
                w.x.into(),
                w.y.into(),
                w.hp.into(),
                w.job as u32,
            ] {
                mix(value.into());
            }
        }
        for r in self.relations.iter().flatten() {
            mix(*r as u64);
        }
        for e in &self.events {
            for value in [
                e.tick,
                e.town.into(),
                e.other.into(),
                e.kind as u64,
                e.value.into(),
            ] {
                mix(value);
            }
        }
        for a in 0..self.towns.len() {
            for b in a + 1..self.towns.len() {
                let accord = self.accords[a][b];
                let grievances = [self.grievances[a][b], self.grievances[b][a]];
                let decree = self.last_decrees[a][b];
                if accord == Accord::None && grievances == [0; 2] && decree.is_none() {
                    continue;
                }
                mix(a as u64);
                mix(b as u64);
                match accord {
                    Accord::None => mix(0),
                    Accord::Truce { until_tick } => {
                        mix(1);
                        mix(until_tick);
                    }
                    Accord::Alliance => mix(2),
                }
                mix(grievances[0].into());
                mix(grievances[1].into());
                mix(decree.unwrap_or(u64::MAX));
            }
        }
        for e in &self.accord_events {
            for n in [e.tick, e.a.into(), e.b.into(), e.kind as u64, e.value] {
                mix(n);
            }
        }
        for v in &self.voyages {
            if v.purpose == VoyagePurpose::Raid {
                mix(0x52414944);
            } else if v.purpose == VoyagePurpose::Supply {
                mix(0x53555050);
                mix(u64::from(v.cargo_food));
            } else if v.purpose == VoyagePurpose::Siege {
                mix(0x53494547);
            }
            for n in [
                v.origin.into(),
                v.destination.into(),
                v.passenger.into(),
                v.phase as u64,
                v.cursor as u64,
                u64::from(v.blocked),
            ] {
                mix(n);
            }
            for &(x, y) in &v.route {
                mix(u64::from(x));
                mix(u64::from(y));
            }
        }
        for e in &self.maritime_events {
            if e.purpose == VoyagePurpose::Raid {
                mix(0x52414944);
            } else if e.purpose == VoyagePurpose::Supply {
                mix(0x53555050);
                mix(u64::from(e.cargo_food));
            } else if e.purpose == VoyagePurpose::Siege {
                mix(0x53494547);
            }
            for n in [
                e.tick,
                e.origin.into(),
                e.destination.into(),
                e.passenger.into(),
                e.kind as u64,
            ] {
                mix(n);
            }
        }
        self.land_caravans.hash_into(&mut mix);
        if let Some(bytes) = self.canonical_migration() {
            for byte in bytes {
                mix(u64::from(byte));
            }
        }
        if self.ruleset != crate::Ruleset::V010 {
            mix(0x52554c45);
            mix(u64::from(self.ruleset as u8));
            for d in &self.decisions {
                mix(0x44454353);
                mix(d.tick);
                mix(u64::from(d.town));
                mix(u64::from(d.other));
                mix(u64::from(d.kind as u8));
                mix(u64::from(d.actor_id));
                mix(u64::from(d.value));
            }
            for (a, row) in self.dispute_causes.iter().enumerate().take(self.towns.len()) {
                for (b, cause) in row.iter().enumerate().take(self.towns.len()) {
                    if let Some(cause) = cause {
                        mix(0x44495350);
                        mix(a as u64);
                        mix(b as u64);
                        mix(u64::from(*cause as u8));
                    }
                }
            }
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn farmhand_moves_by_legal_edges_and_reaches_native_forage() {
        let surface = |x, y| {
            let mut cell = meadow(x, y)?;
            if (x, y) == (11, 10) {
                // Dry impassable ground tests routing; an immediate flood
                // legitimately puts the worker into existing shelter mode.
                cell.material = EntropyMaterial::Air;
            }
            Some(cell)
        };
        let mut civ = Civilizations::new(51, 32);
        assert_eq!(civ.found(Culture::Verdant, 10, 10, surface), Some(1));
        let id = civ.workers()[0].id;
        let plot = (12, 10);
        let mut position = (10, 10);
        let mut harvested = false;
        for tick in 1..=5 {
            let mut received = false;
            civ.step_with_farmhands(
                tick,
                surface,
                |_| crate::industry::Equipment::default(),
                |x, y, job, amount| {
                    if (x, y) == plot && job == Job::Forage && amount > 0 {
                        received = true;
                        1
                    } else {
                        0
                    }
                },
                |_, _| {},
                None,
                |town, worker| {
                    (town == 1 && worker == id).then_some(CivicWorkOrder::Farmhand(plot))
                },
            );
            let assigned = civ.workers().iter().find(|w| w.id == id).unwrap();
            let next = (assigned.x, assigned.y);
            assert!(distance(position, next) <= 1);
            assert_ne!(next, (11, 10));
            if position == plot {
                assert_eq!(assigned.job, Job::Forage);
                harvested |= received;
            }
            position = next;
        }
        assert_eq!(position, plot);
        assert!(
            harvested,
            "the actual job must reach and use the original harvest callback"
        );
    }

    #[test]
    fn step_digest_rechecks_lost_replaced_and_new_controllers() {
        for frontier in [false, true] {
            let mut civ = Civilizations::new_with_frontier(9181, 64, crate::Ruleset::V020, frontier);
            civ.found(Culture::Verdant, 26, 28, meadow).unwrap();
            let step = civ.step_with_farmhands(
                1, meadow, |_| Default::default(), |_, _, _, _| 0, |_, _| {}, None, |_, _| None,
            );
            let original = civ.state_hash();
            assert_eq!(civ.finish_step_hash(step), original);
            // Town stores remain part of both hashes even without any neural update.
            let stable = civ.neural_digest();
            civ.towns[0].food += 1;
            assert_ne!(civ.finish_step_hash(Some(stable)), original);

            let before = civ.neural_digest();
            for worker in civ.workers.clone() {
                let prior = civ.neural_digest();
                assert!(civ.apply_calamity_hit(worker.id, 200, 1));
                assert_eq!(civ.finish_step_hash(Some(prior)), civ.state_hash());
            }
            let vacant = civ.neural_digest();
            civ.found(Culture::Stonekin, 32, 30, meadow).unwrap();
            assert_eq!(civ.finish_step_hash(Some(vacant)), civ.state_hash());
            assert_eq!(civ.cortex.live_agents(), before.live);
            assert_ne!(before.next_id, civ.next_id);
            assert_eq!(civ.finish_step_hash(Some(before)), civ.state_hash());
            let previous_tick = civ.neural_digest();
            civ.step(2, meadow);
            assert_eq!(civ.finish_step_hash(Some(previous_tick)), civ.state_hash());
        }
    }

    #[test]
    fn real_worker_loss_appoints_a_stable_successor_and_then_records_vacancy_once() {
        let run = || {
            let mut c = Civilizations::new(96, 64);
            let town = c.found(Culture::Dawnfolk, 20, 20, meadow).unwrap();
            assert_eq!(
                c.leader(town),
                Some(CivicLeader {
                    worker_id: 1,
                    since_tick: 0
                })
            );
            assert_eq!(c.leader(99), None);
            c.workers[0].hp = 8;
            c.workers[1].hp = 71;
            c.workers[1].x = 21;
            c.workers[2].x = 22;
            assert_eq!(
                c.leader(town).unwrap().worker_id,
                1,
                "low health alone doesn't displace incumbent"
            );
            c.step(1, |x, y| {
                meadow(x, y).map(|mut tile| {
                    if (x, y) == (20, 20) {
                        tile.burning = true;
                    }
                    tile
                })
            });
            assert!(c
                .events()
                .any(|e| e.kind == EventKind::Lost && e.value == 1));
            assert_eq!(
                c.leader(town),
                Some(CivicLeader {
                    worker_id: 3,
                    since_tick: 1
                })
            );
            assert_eq!(
                c.leadership_events().next_back().copied(),
                Some(LeadershipEvent {
                    tick: 1,
                    town,
                    previous: Some(1),
                    next: Some(3),
                })
            );
            for w in &mut c.workers {
                w.hp = 8;
            }
            let fire = |x, y| {
                meadow(x, y).map(|mut t| {
                    t.burning = true;
                    t
                })
            };
            c.step(2, fire);
            assert_eq!(c.towns()[0].residents, 0);
            assert_eq!(c.leader(town), None);
            assert_eq!(
                c.leadership_events().next_back().copied(),
                Some(LeadershipEvent {
                    tick: 2,
                    town,
                    previous: Some(3),
                    next: None,
                })
            );
            c.step(3, fire);
            assert_eq!(c.leadership_events().count(), 3);
            c.state_hash()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn public_journal_replays_founder_appointment_and_real_lava_vacancy() {
        use crate::{
            journal::{Command, Journal, Receipt},
            Preset, Tool, World,
        };
        let mut w = World::new(3, Preset::BoxWorld, 32).unwrap();
        let mut j = Journal::new(3, Preset::BoxWorld, 32).unwrap();
        assert_eq!(
            j.commit(
                &mut w,
                Command::Found {
                    x: 10,
                    y: 16,
                    culture: Culture::Dawnfolk
                }
            )
            .unwrap(),
            Receipt::Found(1)
        );
        let starter = j.encode();
        let (_, before) = Journal::reopen(&starter).unwrap();
        assert_eq!(
            w.canonical_bytes().unwrap(),
            before.canonical_bytes().unwrap()
        );
        assert_eq!(before.civilizations().leader(1).unwrap().worker_id, 1);
        for y in 13..=19 {
            for x in 7..=13 {
                j.commit(
                    &mut w,
                    Command::Terrain {
                        x,
                        y,
                        tool: Tool::Lava,
                    },
                )
                .unwrap();
            }
        }
        for _ in 0..20 {
            j.advance(&mut w).unwrap();
        }
        let c = w.civilizations();
        assert_eq!(c.towns()[0].residents, 0);
        assert_eq!(c.leader(1), None);
        assert_eq!(c.leadership_events().count(), 2);
        assert!(c
            .leadership_events()
            .next_back()
            .is_some_and(|e| e.previous == Some(1) && e.next.is_none()));
        let final_bytes = j.encode();
        let (cold_j, cold) = Journal::reopen(&final_bytes).unwrap();
        assert_eq!(cold_j.encode(), final_bytes);
        assert_eq!(
            w.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
        assert_eq!(
            c.leadership_events().copied().collect::<Vec<_>>(),
            cold.civilizations()
                .leadership_events()
                .copied()
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn established_dry_dockside_leader_authorizes_only_paid_famine_aid() {
        let mut c = Civilizations::new(97, 64);
        c.found(Culture::Stonekin, 20, 20, meadow).unwrap();
        c.found(Culture::Verdant, 26, 20, meadow).unwrap();
        c.decree(1, 2, Decree::Alliance).unwrap();
        c.towns[0].food = 40;
        c.towns[1].food = 0;
        c.towns[1].hungry_ticks = 16;
        c.tick = AID_TENURE_TICKS - 1;
        c.diplomacy(&meadow);
        assert_eq!((c.towns[0].food, c.towns[1].food), (38, 2));
        c.tick += 1;
        c.workers[0].x = 21;
        c.diplomacy(&meadow);
        assert_eq!((c.towns[0].food, c.towns[1].food), (36, 4));
        c.towns[1].food = 0;
        c.workers[0].x = 20;
        c.diplomacy(&|x, y| {
            meadow(x, y).map(|mut t| {
                if x == 23 {
                    t.water_mu = 400;
                }
                t
            })
        });
        assert_eq!((c.towns[0].food, c.towns[1].food), (36, 0));
        c.diplomacy(&meadow);
        assert_eq!((c.towns[0].food, c.towns[1].food), (33, 3));
        let event = c.accord_events().next_back().unwrap();
        assert_eq!((event.kind, event.value), (AccordEventKind::AlliedAid, 3));
    }

    #[test]
    fn native_caution_remembers_actual_flood_and_retires_to_safe_work_path() {
        let trial = |wet: bool| {
            let mut c = Civilizations::new(241, 64);
            c.found(Culture::Dawnfolk, 20, 20, meadow).unwrap();
            let id = c.workers[0].id;
            c.workers[0].x = 22;
            let threat = |x, y| {
                meadow(x, y).map(|mut cell| {
                    if wet && (x, y) == (23, 20) {
                        cell.water_mu = 600;
                    }
                    cell
                })
            };
            c.step(1, threat);
            let first = c.workers.iter().find(|w| w.id == id).unwrap().x;
            let remembered: Vec<_> = c.environment_memories(id).collect();
            let brain = c.neural_snapshot(id).unwrap();
            if wet {
                assert_eq!(
                    remembered,
                    [EnvironmentalMemory {
                        tick: 1,
                        kind: EnvironmentalIncident::Flood,
                        x: 23,
                        y: 20
                    }]
                );
                assert_eq!(first, 21);
                assert_eq!(brain.inputs[7], -1.0);
                assert_eq!(brain.proposed_action, Some(Job::Rest as usize));
                assert_eq!(brain.executed_action, Some(Job::Rest as usize));
                assert_eq!(c.workers[0].job, Job::Rest);
            } else {
                assert!(remembered.is_empty());
                assert!(brain.inputs[7] >= 0.0);
            }
            // Same-tick and sustained visibility do not add incident rows.
            let freeze = c.state_hash();
            c.step(1, threat);
            assert_eq!(c.state_hash(), freeze);
            c.workers[0].x = 22;
            c.step(2, threat);
            assert_eq!(c.environment_memories(id).count(), usize::from(wet));
            // The observed dry control has no retreat; the first dry step of
            // the formerly wet realm can still react to its real episode.
            c.workers[0].x = 22;
            c.step(3, meadow);
            assert_eq!(c.neural_snapshot(id).unwrap().inputs[7] == -1.0, wet);
            c.step(CAUTION_TICKS + 2, meadow);
            assert!(c.neural_snapshot(id).unwrap().inputs[7] >= 0.0);
            assert_eq!(c.environment_memories(id).count(), usize::from(wet));
            c.state_hash()
        };
        assert_eq!(trial(true), trial(true));
        assert_ne!(trial(true), trial(false));
    }

    #[test]
    fn same_hazard_respects_cooldown_and_native_episode_bank_cap() {
        let mut c = Civilizations::new(242, 64);
        c.found(Culture::Dawnfolk, 20, 20, meadow).unwrap();
        let id = c.workers[0].id;
        let fire = |x, y| {
            meadow(x, y).map(|mut cell| {
                if (x, y) == (21, 20) {
                    cell.burning = true;
                }
                cell
            })
        };
        c.step(1, fire);
        c.step(INCIDENT_COOLDOWN, fire);
        assert_eq!(c.environment_memories(id).count(), 1);
        for n in 1..=5 {
            c.step(1 + n * INCIDENT_COOLDOWN, fire);
        }
        let records: Vec<_> = c.environment_memories(id).collect();
        assert_eq!(records.len(), 4);
        assert!(records
            .iter()
            .all(|r| r.kind == EnvironmentalIncident::Fire && (r.x, r.y) == (21, 20)));
        assert_eq!(records[0].tick, 1 + 2 * INCIDENT_COOLDOWN);
        assert_eq!(records[3].tick, 1 + 5 * INCIDENT_COOLDOWN);
        assert_eq!(
            c.memory.inspect_readonly(u64::from(id)).unwrap().episodic[0].other_actor,
            0
        );
    }

    #[test]
    fn decreed_truce_stops_real_strike_then_native_grievance_can_resume_war() {
        let run = || {
            let mut civ = Civilizations::new(91, 64);
            civ.found(Culture::Emberborn, 20, 20, meadow).unwrap();
            civ.found(Culture::Dawnfolk, 26, 20, meadow).unwrap();
            let attacker = civ.workers.iter().position(|w| w.town == 1).unwrap();
            let defender = civ.workers.iter().position(|w| w.town == 2).unwrap();
            civ.towns[0].hungry_ticks = 8;
            civ.diplomacy(&meadow);
            assert_eq!(civ.relation(1, 2), Some(Relation::War));
            let contact = |c: &mut Civilizations| {
                c.workers[attacker].x = 22;
                c.workers[attacker].y = 20;
                c.workers[attacker].job = Job::Patrol;
                c.workers[defender].x = 23;
                c.workers[defender].y = 20;
            };
            contact(&mut civ);
            for _ in 0..5 {
                civ.fight(&meadow);
            }
            let before_hp = civ.workers[defender].hp;
            assert!(before_hp < 100);
            assert_eq!(civ.grievance(2, 1), Some(100 - before_hp));
            assert_eq!(civ.grievance(1, 2), Some(0));
            assert_eq!(civ.decree(2, 1, Decree::Truce), Ok(()));
            assert_eq!(
                civ.accord(1, 2),
                Some(Accord::Truce {
                    until_tick: TRUCE_TICKS
                })
            );
            assert_eq!(civ.relation(1, 2), Some(Relation::Neutral));
            let declared = civ.state_hash();
            assert_eq!(
                civ.decree(1, 2, Decree::Alliance),
                Err(DecreeError::CoolingDown)
            );
            assert_eq!(civ.state_hash(), declared);
            civ.fight(&meadow);
            assert_eq!(civ.workers[defender].hp, before_hp);

            // Advance the controlled scenario to the exact expiry boundary.
            // No food scarcity is manufactured after the truce.
            civ.towns[0].hungry_ticks = 0;
            civ.step(TRUCE_TICKS - 1, meadow);
            assert!(matches!(civ.accord(1, 2), Some(Accord::Truce { .. })));
            civ.step(TRUCE_TICKS, meadow);
            assert_eq!(civ.accord(1, 2), Some(Accord::None));
            assert_eq!(civ.relation(1, 2), Some(Relation::War));
            contact(&mut civ);
            let hp = civ.workers[defender].hp;
            civ.fight(&meadow);
            assert!(civ.workers[defender].hp < hp);
            let latest = civ.accord_events().next_back().unwrap();
            assert_eq!(
                (latest.tick, latest.kind),
                (TRUCE_TICKS, AccordEventKind::TruceExpired)
            );
            civ.state_hash()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn alliance_moves_paid_food_over_dry_route_while_truce_does_not() {
        let mut civ = Civilizations::new(92, 64);
        civ.found(Culture::Stonekin, 20, 20, meadow).unwrap();
        civ.found(Culture::Verdant, 26, 20, meadow).unwrap();
        civ.towns[0].food = 40;
        civ.towns[1].food = 0;
        assert_eq!(
            civ.decree(1, 1, Decree::Alliance),
            Err(DecreeError::SameVillage)
        );
        assert_eq!(
            civ.decree(1, 3, Decree::Alliance),
            Err(DecreeError::UnknownVillage)
        );
        civ.decree(1, 2, Decree::Truce).unwrap();
        civ.diplomacy(&meadow);
        assert_eq!((civ.towns[0].food, civ.towns[1].food), (40, 0));
        civ.tick = DECREE_COOLDOWN_TICKS;
        civ.decree(1, 2, Decree::Alliance).unwrap();
        civ.diplomacy(&|x, y| {
            meadow(x, y).map(|mut t| {
                if x == 23 {
                    t.water_mu = 400;
                }
                t
            })
        });
        assert_eq!((civ.towns[0].food, civ.towns[1].food), (40, 0));
        civ.diplomacy(&meadow);
        assert_eq!((civ.towns[0].food, civ.towns[1].food), (38, 2));
        assert_eq!(civ.accord(1, 2), Some(Accord::Alliance));
        assert_eq!(civ.relation(1, 2), Some(Relation::Neutral));
        assert_eq!(
            civ.accord_events().next_back().unwrap().kind,
            AccordEventKind::AlliedAid
        );
        civ.tick = TRUCE_TICKS + DECREE_COOLDOWN_TICKS;
        civ.expire_accords();
        assert_eq!(civ.accord(1, 2), Some(Accord::Alliance));
        civ.decree(2, 1, Decree::Dissolve).unwrap();
        assert_eq!(civ.accord(1, 2), Some(Accord::None));
        civ.towns[1].residents = 0;
        assert_eq!(
            civ.decree(1, 2, Decree::Alliance),
            Err(DecreeError::EmptyVillage)
        );
        assert!(
            Culture::Emberborn.territorial_pressure().hunger_trigger
                < Culture::Verdant.territorial_pressure().hunger_trigger
        );
    }

    fn harbor_fixture() -> (Civilizations, eidolith::entropy::EntropyWorld) {
        harbor_fixture_pair(Culture::Dawnfolk)
    }

    fn harbor_fixture_pair(
        destination: Culture,
    ) -> (Civilizations, eidolith::entropy::EntropyWorld) {
        use eidolith::entropy::{EdgePolicy, EntropyGeometry, EntropyWorld};
        let mut w = EntropyWorld::new(
            32,
            32,
            EntropyGeometry::TopDownPlanar,
            EdgePolicy::ClosedReflective,
            32,
        )
        .unwrap();
        for y in 8..=14 {
            for x in 4..=16 {
                let mut tile = meadow(x as u16, y as u16).unwrap();
                if (7..=11).contains(&x) {
                    tile.water_mu = 640;
                    tile.material = EntropyMaterial::Sand;
                    tile.vegetation_mu = 0;
                }
                w.set_cell(x, y, tile).unwrap();
            }
        }
        let mut c = Civilizations::new(13, 32);
        let cell = |x, y| w.get_cell(i32::from(x), i32::from(y));
        assert_eq!(c.found(Culture::Dawnfolk, 6, 10, cell), Some(1));
        assert_eq!(c.found(destination, 12, 10, cell), Some(2));
        c.towns[0].wood = 10;
        (c, w)
    }

    #[test]
    fn allied_supply_delivers_exact_parcel_on_dry_landing_and_returns_same_crew() {
        let (mut c, w) = harbor_fixture_pair(Culture::Emberborn);
        let terrain = |x, y| w.get_cell(i32::from(x), i32::from(y));
        c.towns[0].food = 100;
        let initial = c.state_hash();
        assert_eq!(c.launch_supply(1, 2, terrain), Err(VoyageError::NotAllied));
        assert_eq!(initial, c.state_hash());
        c.decree(1, 2, Decree::Alliance).unwrap();
        let initial_food = c.towns[1].food;
        let residents = (c.towns[0].residents, c.towns[1].residents);
        c.launch_supply(1, 2, terrain).unwrap();
        let crew = c.voyages[0].passenger;
        assert_eq!(c.towns[0].food, 100 - VOYAGE_FOOD - SUPPLY_FOOD);
        for x in 7..=11 {
            c.step_voyages(&terrain);
            assert_eq!(c.voyages[0].position, (x, 10));
            assert_eq!(c.towns[1].food, initial_food);
        }
        c.step_voyages(&terrain);
        assert_eq!(c.towns[1].food, initial_food + SUPPLY_FOOD);
        assert_eq!(c.voyages[0].cargo_food, 0);
        assert_eq!(c.voyages[0].phase, VoyagePhase::Returning);
        for _ in 0..6 {
            c.step_voyages(&terrain);
        }
        assert!(c.voyages.is_empty());
        let worker = c.workers.iter().find(|w| w.id == crew).unwrap();
        assert_eq!((worker.town, worker.x, worker.y), (1, 6, 10));
        assert_eq!((c.towns[0].residents, c.towns[1].residents), residents);
        let events = c
            .maritime_events()
            .map(|e| (e.kind, e.cargo_food))
            .collect::<Vec<_>>();
        assert_eq!(
            events,
            vec![
                (MaritimeKind::Launched, SUPPLY_FOOD),
                (MaritimeKind::Delivered, SUPPLY_FOOD),
                (MaritimeKind::Returned, 0)
            ]
        );
    }

    #[test]
    fn frontier_hundred_ship_capacity_moves_one_paid_crew_per_real_harbor_and_back() {
        // Constructed capacity test. Keep it separate from hands-off observations.
        let terrain=|x:u16,y:u16| {
            let mut c=meadow(x,y)?;
            if (5..=11).contains(&(x%20)) && y%12==4 {c.water_mu=256;}
            Some(c)
        };
        let mut c=Civilizations::new_with_frontier(87,256,crate::Ruleset::V020,true);
        let mut crews=std::collections::BTreeSet::new();
        for y in (4..124).step_by(12) {
            for x in (4..204).step_by(20) {
                let a=c.found(Culture::Verdant,x,y,terrain).unwrap();
                let b=c.found(Culture::Stonekin,x+8,y,terrain).unwrap();
                let source=&mut c.towns[a as usize-1];
                source.food=100;
                source.wood=12;
                c.decree(a,b,Decree::Alliance).unwrap();
                c.launch_supply(a,b,terrain).unwrap();
                let crew=c.voyages().last().unwrap().passenger;
                assert!(crews.insert(crew) && c.worker_away(crew));
                assert_ne!(c.leader(a).unwrap().worker_id,crew);
                assert_eq!(c.towns[a as usize-1].wood,12-VOYAGE_WOOD);
                assert_eq!(c.towns[a as usize-1].food,100-VOYAGE_FOOD-SUPPLY_FOOD);
            }
        }
        assert_eq!((c.towns.len(),c.workers.len(),c.voyages.len()),(200,1000,100));
        for _ in 0..8 {c.step_voyages(&terrain);}
        assert!(c.towns.iter().skip(1).step_by(2).all(|t|t.food==18+SUPPLY_FOOD));
        assert!(c.voyages().iter().all(|ship|ship.cargo_food==0 && ship.phase==VoyagePhase::Returning));
        for _ in 0..8 {c.step_voyages(&terrain);}
        assert!(c.voyages().is_empty());
        for w in c.workers().iter().filter(|w|crews.contains(&w.id)){
            let t=c.towns[w.town as usize-1];
            assert_eq!((w.x,w.y),(t.x,t.y));
            assert!(!c.worker_away(w.id));
        }
    }

    #[test]
    fn allied_supply_broken_pact_or_flood_refunds_only_undelivered_parcel() {
        for break_pact in [false, true] {
            let (mut c, mut w) = harbor_fixture_pair(Culture::Emberborn);
            c.towns[0].food = 100;
            c.decree(1, 2, Decree::Alliance).unwrap();
            let original = c.towns[1].food;
            c.launch_supply(1, 2, |x, y| w.get_cell(x.into(), y.into()))
                .unwrap();
            let crew = c.voyages[0].passenger;
            for _ in 0..2 {
                c.step_voyages(&|x, y| w.get_cell(x.into(), y.into()));
            }
            if break_pact {
                c.tick += DECREE_COOLDOWN_TICKS;
                c.decree(1, 2, Decree::Dissolve).unwrap();
            } else {
                let mut flooded = w.get_cell(12, 10).unwrap();
                flooded.water_mu = 640;
                w.set_cell(12, 10, flooded).unwrap();
            }
            let origin_on_launch = c.towns[0].food;
            c.towns[0].food = MAX_STOCK;
            for _ in 0..18 {
                c.step_voyages(&|x, y| w.get_cell(x.into(), y.into()));
            }
            assert_eq!(c.voyages[0].position, (7, 10));
            assert_eq!(c.voyages[0].cargo_food, SUPPLY_FOOD);
            assert_eq!(c.towns[1].food, original);
            assert!(!c
                .maritime_events()
                .any(|e| e.kind == MaritimeKind::Delivered));
            c.towns[0].food = origin_on_launch;
            c.step_voyages(&|x, y| w.get_cell(x.into(), y.into()));
            assert!(c.voyages.is_empty());
            assert_eq!(c.towns[0].food, 100 - VOYAGE_FOOD);
            assert_eq!(
                c.maritime_events()
                    .filter(|e| e.kind == MaritimeKind::Reclaimed)
                    .count(),
                1
            );
            let worker = c.workers.iter().find(|w| w.id == crew).unwrap();
            assert_eq!((worker.town, worker.x, worker.y), (1, 6, 10));
        }
    }

    #[test]
    fn hostile_landing_moves_one_existing_worker_with_original_allegiance() {
        let run = || {
            let (mut c, w) = harbor_fixture_pair(Culture::Emberborn);
            let terrain = |x, y| w.get_cell(i32::from(x), i32::from(y));
            let peace = c.state_hash();
            assert_eq!(c.launch_raid(1, 2, terrain), Err(VoyageError::NotAtWar));
            assert_eq!(c.state_hash(), peace);
            c.towns[1].hungry_ticks = Culture::Emberborn.territorial_pressure().hunger_trigger;
            c.diplomacy(&terrain);
            assert_eq!(c.relation(1, 2), Some(Relation::War));
            let before = c.towns[0];
            c.launch_raid(1, 2, terrain).unwrap();
            let v = &c.voyages()[0];
            assert_eq!(v.purpose, VoyagePurpose::Raid);
            let id = v.passenger;
            let brain = c.workers.iter().find(|w| w.id == id).unwrap().brain;
            assert_eq!(
                (before.wood - c.towns[0].wood, before.food - c.towns[0].food),
                (VOYAGE_WOOD, VOYAGE_FOOD)
            );
            for t in 1..=5 {
                c.step(t, terrain);
                assert_eq!(c.voyages()[0].position, (6 + t as u16, 10));
            }
            c.step(6, terrain);
            assert!(c.voyages().is_empty());
            let worker = c.workers.iter().find(|w| w.id == id).unwrap();
            assert_eq!(
                (worker.town, worker.x, worker.y, worker.brain),
                (1, 12, 10, brain)
            );
            assert_eq!(
                (c.towns[0].residents, c.towns[1].residents, c.workers.len()),
                (3, 3, 6)
            );
            let last = c.maritime_events().next_back().unwrap();
            assert_eq!(
                (last.kind, last.purpose, last.passenger),
                (MaritimeKind::Arrived, VoyagePurpose::Raid, id)
            );
            c.step(7, terrain);
            assert_eq!(c.neural_snapshot(id).unwrap().stable_agent_id, id.into());
            c.state_hash()
        };
        assert_eq!(run(), run());
    }

    #[test]
    fn flooded_or_ice_barred_hostile_route_never_pays_and_ceasefire_returns() {
        let (mut c, mut w) = harbor_fixture_pair(Culture::Emberborn);
        c.towns[1].hungry_ticks = 8;
        c.diplomacy(&|x, y| w.get_cell(x.into(), y.into()));
        let dry = w.get_cell(12, 10).unwrap();
        let mut flooded = dry;
        flooded.water_mu = 650;
        w.set_cell(12, 10, flooded).unwrap();
        let before = c.state_hash();
        assert_eq!(
            c.launch_raid(1, 2, |x, y| w.get_cell(x.into(), y.into())),
            Err(VoyageError::Harbor)
        );
        assert_eq!(c.state_hash(), before);
        w.set_cell(12, 10, dry).unwrap();
        for y in 8..=14 {
            let mut water = w.get_cell(9, y).unwrap();
            water.ice_mu = 96;
            w.set_cell(9, y, water).unwrap();
        }
        assert_eq!(
            c.launch_raid(1, 2, |x, y| w.get_cell(x.into(), y.into())),
            Err(VoyageError::NoSeaLane)
        );
        assert_eq!(c.state_hash(), before);
        for y in 8..=14 {
            let mut water = w.get_cell(9, y).unwrap();
            water.ice_mu = 0;
            w.set_cell(9, y, water).unwrap();
        }
        let terrain = |x, y| w.get_cell(i32::from(x), i32::from(y));
        c.launch_raid(1, 2, terrain).unwrap();
        let id = c.voyages()[0].passenger;
        c.step(1, terrain);
        c.step(2, terrain);
        c.decree(1, 2, Decree::Truce).unwrap();
        c.step(3, terrain);
        assert_eq!(
            (c.voyages()[0].phase, c.voyages()[0].position),
            (VoyagePhase::Returning, (7, 10))
        );
        c.step(4, terrain);
        let returned = c.workers.iter().find(|a| a.id == id).unwrap();
        assert_eq!((returned.town, returned.x, returned.y), (1, 6, 10));
        assert!(c.voyages().is_empty());
        assert!(c
            .maritime_events()
            .any(|e| e.kind == MaritimeKind::Returned && e.purpose == VoyagePurpose::Raid));
        assert!(!c.maritime_events().any(|e| e.kind == MaritimeKind::Arrived));
    }

    #[test]
    fn hostile_boat_holds_then_returns_from_a_flooded_live_landing() {
        let (mut c, mut w) = harbor_fixture_pair(Culture::Emberborn);
        c.towns[1].hungry_ticks = 8;
        c.diplomacy(&|x, y| w.get_cell(x.into(), y.into()));
        c.launch_raid(1, 2, |x, y| w.get_cell(x.into(), y.into()))
            .unwrap();
        let id = c.voyages()[0].passenger;
        for t in 1..=5 {
            c.step(t, |x, y| w.get_cell(x.into(), y.into()));
        }
        let mut harbor = w.get_cell(12, 10).unwrap();
        harbor.water_mu = 650;
        w.set_cell(12, 10, harbor).unwrap();
        for t in 6..=8 {
            c.step(t, |x, y| w.get_cell(x.into(), y.into()));
            assert_eq!(c.voyages()[0].position, (11, 10));
        }
        assert_eq!(c.voyages()[0].phase, VoyagePhase::Returning);
        assert!(c
            .maritime_events()
            .any(|e| e.kind == MaritimeKind::Blocked && e.purpose == VoyagePurpose::Raid));
        for t in 9..=13 {
            c.step(t, |x, y| w.get_cell(x.into(), y.into()));
        }
        let w = c.workers.iter().find(|w| w.id == id).unwrap();
        assert_eq!((w.town, w.x, w.y), (1, 6, 10));
        assert!(c.voyages().is_empty());
        assert_eq!(
            c.maritime_events().next_back().unwrap().kind,
            MaritimeKind::Returned
        );
        assert!(!c.maritime_events().any(|r| r.kind == MaritimeKind::Arrived));
    }
    #[test]
    fn tidecraft_crosses_real_entropy_tiles_and_moves_exactly_one_existing_identity() {
        let (mut c, w) = harbor_fixture();
        let cell = |x, y| w.get_cell(i32::from(x), i32::from(y));
        let before = c.towns[0];
        c.launch_voyage(1, 2, cell).unwrap();
        assert_eq!(
            (before.wood - c.towns[0].wood, before.food - c.towns[0].food),
            (VOYAGE_WOOD, VOYAGE_FOOD)
        );
        let passenger = c.voyages()[0].passenger;
        let original_handle = c
            .workers()
            .iter()
            .find(|w| w.id == passenger)
            .unwrap()
            .brain;
        assert_eq!(c.voyages()[0].position, (6, 10));
        for tick in 1..=5 {
            c.step(tick, cell);
            assert_eq!(c.voyages()[0].position, (6 + tick as u16, 10));
            assert_eq!(
                c.workers().iter().find(|w| w.id == passenger).unwrap().town,
                1
            );
        }
        c.step(6, cell);
        assert!(c.voyages().is_empty());
        assert_eq!(
            (
                c.towns()[0].residents,
                c.towns()[1].residents,
                c.workers().len()
            ),
            (2, 4, 6)
        );
        let rider = c.workers().iter().find(|w| w.id == passenger).unwrap();
        assert_eq!(
            (rider.town, rider.x, rider.y, rider.brain),
            (2, 12, 10, original_handle)
        );
        assert_eq!(
            c.maritime_events().last().unwrap().kind,
            MaritimeKind::Arrived
        );
    }

    #[test]
    fn voyage_preview_uses_first_native_blocker_and_exact_debit_without_mutation() {
        let (mut c, mut ground) = harbor_fixture();
        let original = ground.get_cell(12, 10).unwrap();
        ground
            .set_cell(
                12,
                10,
                EntropyCell {
                    water_mu: 640,
                    ..original
                },
            )
            .unwrap();
        let previous_food = c.towns[0].food;
        c.towns[0].food = 0;
        let read = |x: u16, y: u16| ground.get_cell(x.into(), y.into());
        let before = c.state_hash();
        let low = c.voyage_preview(1, 2, VoyagePurpose::Migration, read);
        assert_eq!(low.blocker, Some(VoyageError::Supplies));
        assert_eq!(
            low.food_required,
            Some(u16::from(c.towns[0].residents) * 2 + VOYAGE_FOOD)
        );
        assert_eq!(low.passenger, None);
        assert_eq!(c.launch_voyage(1, 2, read), Err(VoyageError::Supplies));
        assert_eq!(c.state_hash(), before);
        c.towns[0].food = previous_food;
        let before = c.state_hash();
        let flooded = c.voyage_preview(1, 2, VoyagePurpose::Migration, read);
        assert_eq!(flooded.blocker, Some(VoyageError::Harbor));
        assert_eq!(c.launch_voyage(1, 2, read), Err(VoyageError::Harbor));
        assert_eq!(c.state_hash(), before);
        ground.set_cell(12, 10, original).unwrap();
        let read = |x: u16, y: u16| ground.get_cell(x.into(), y.into());
        let ready = c.voyage_preview(1, 2, VoyagePurpose::Migration, read);
        assert_eq!(ready.blocker, None);
        assert_eq!(ready.wood_cost, VOYAGE_WOOD);
        assert_eq!(ready.food_cost, VOYAGE_FOOD);
        assert_eq!(ready.route_edges, Some(6));
        assert_eq!(c.state_hash(), before);
        let old = c.towns[0];
        c.launch_voyage(1, 2, read).unwrap();
        let voyage = &c.voyages()[0];
        assert_eq!(Some(voyage.passenger), ready.passenger);
        assert_eq!(Some(voyage.route.len() - 1), ready.route_edges);
        assert_eq!(old.wood - c.towns[0].wood, ready.wood_cost);
        assert_eq!(old.food - c.towns[0].food, ready.food_cost);
    }

    #[test]
    fn flood_rejects_launch_without_debit_and_mid_voyage_flood_returns_same_passenger() {
        let (mut c, mut w) = harbor_fixture();
        let original = w.get_cell(12, 10).unwrap();
        let mut flood = original;
        flood.water_mu = 640;
        w.set_cell(12, 10, flood).unwrap();
        let before = c.state_hash();
        assert_eq!(
            c.launch_voyage(1, 2, |x, y| w.get_cell(x.into(), y.into())),
            Err(VoyageError::Harbor)
        );
        assert_eq!(c.state_hash(), before);
        w.set_cell(12, 10, original).unwrap();
        c.launch_voyage(1, 2, |x, y| w.get_cell(x.into(), y.into()))
            .unwrap();
        let passenger = c.voyages()[0].passenger;
        for tick in 1..=5 {
            c.step(tick, |x, y| w.get_cell(x.into(), y.into()));
        }
        w.set_cell(12, 10, flood).unwrap();
        for tick in 6..=8 {
            c.step(tick, |x, y| w.get_cell(x.into(), y.into()));
            assert_eq!(c.voyages()[0].position, (11, 10));
        }
        assert_eq!(c.voyages()[0].phase, VoyagePhase::Returning);
        let mut prior = c.voyages()[0].position;
        for tick in 9..=13 {
            c.step(tick, |x, y| w.get_cell(x.into(), y.into()));
            let r = c.workers().iter().find(|w| w.id == passenger).unwrap();
            assert_eq!(distance(prior, (r.x, r.y)), 1);
            assert_eq!(r.town, 1);
            prior = (r.x, r.y);
        }
        assert_eq!(c.towns()[1].residents, 3);
        let source_births = c
            .events()
            .filter(|e| e.town == 1 && e.kind == EventKind::Birth)
            .count();
        assert_eq!(usize::from(c.towns()[0].residents), 3 + source_births);
        assert_eq!(c.workers().len(), 6 + source_births);
        assert!(c.voyages().is_empty());
        assert_eq!(
            c.maritime_events().last().unwrap().kind,
            MaritimeKind::Returned
        );
        assert!(!c.maritime_events().any(|r| r.kind == MaritimeKind::Arrived));
    }

    #[test]
    fn drought_grounding_holds_waterborne_identity_until_route_recovers() {
        let (mut c, mut w) = harbor_fixture();
        c.launch_voyage(1, 2, |x, y| w.get_cell(x.into(), y.into()))
            .unwrap();
        c.step(1, |x, y| w.get_cell(x.into(), y.into()));
        let original = w.get_cell(7, 10).unwrap();
        let mut dry = original;
        dry.water_mu = 0;
        w.set_cell(7, 10, dry).unwrap();
        for tick in 2..=5 {
            c.step(tick, |x, y| w.get_cell(x.into(), y.into()));
        }
        assert_eq!(c.voyages()[0].position, (7, 10));
        assert_eq!(c.voyages()[0].phase, VoyagePhase::Returning);
        w.set_cell(7, 10, original).unwrap();
        c.step(6, |x, y| w.get_cell(x.into(), y.into()));
        assert!(c.voyages().is_empty());
        assert_eq!(
            c.maritime_events().last().unwrap().kind,
            MaritimeKind::Returned
        );
    }
    fn meadow(_: u16, _: u16) -> Option<EntropyCell> {
        Some(EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 30,
            soil_moisture_mu: 40,
            ..Default::default()
        })
    }
    fn dry(_: u16, _: u16) -> Option<EntropyCell> {
        Some(EntropyCell {
            material: EntropyMaterial::Stone,
            ..Default::default()
        })
    }
    #[test]
    fn four_traits_are_real_and_flood_cannot_found() {
        let mut c = Civilizations::new(42, 64);
        for (i, k) in Culture::ALL.into_iter().enumerate() {
            assert!(c.found(k, 5 + (i as u16) * 10, 10, meadow).is_some());
        }
        assert_eq!(c.workers().len(), 12);
        assert_eq!(c.owner_at(5, 10), Some(1));
        assert_eq!(c.owner_at(5, 25), None);
        assert!(c
            .found(Culture::Verdant, 45, 30, |x, y| meadow(x, y).map(
                |mut t| {
                    t.water_mu = 100;
                    t
                }
            ))
            .is_none());
        assert!(c
            .found(Culture::Emberborn, 47, 30, |x, y| meadow(x, y).map(
                |mut t| {
                    t.temp_d10 = 650;
                    t
                }
            ))
            .is_some());
        assert!(c
            .found(Culture::Verdant, 47, 47, |x, y| meadow(x, y).map(
                |mut t| {
                    t.temp_d10 = 650;
                    t
                }
            ))
            .is_none());
        c.step(1, meadow);
        assert!(c.towns()[0].food > c.towns()[1].food);
        assert!(c.neural_snapshot(1).is_some());
        assert_eq!(c.flight_record().unwrap().state_hash, c.state_hash());
    }
    #[test]
    fn actual_supply_and_contact_drive_war_then_truce() {
        let mut c = Civilizations::new(7, 64);
        c.found(Culture::Stonekin, 20, 20, dry).unwrap();
        c.found(Culture::Verdant, 26, 20, dry).unwrap();
        for tick in 1..=100 {
            c.step(tick, dry);
        }
        assert!(c.events().any(|e| e.kind == EventKind::War));
        assert_eq!(c.relation(1, 2), Some(Relation::War));
        for t in &mut c.towns {
            t.food = 80;
            t.hungry_ticks = 0;
        }
        // Directly exercise the same stage used every 8 ticks; no travel or
        // combat result is fabricated by the diplomacy transition.
        c.diplomacy(&dry);
        assert_eq!(c.relation(1, 2), Some(Relation::Trade));
        assert!(c.events().any(|e| e.kind == EventKind::Truce));
    }
    #[test]
    fn live_channel_blocks_paid_exchange_without_destroying_stocks() {
        let mut c = Civilizations::new(8, 64);
        c.found(Culture::Stonekin, 20, 20, meadow).unwrap();
        c.found(Culture::Verdant, 26, 20, meadow).unwrap();
        c.towns[0].stone = 30;
        c.towns[1].wood = 30;
        let before = c.towns.clone();
        c.diplomacy(&|x, y| {
            meadow(x, y).map(|mut t| {
                if x == 23 {
                    t.water_mu = 80;
                }
                t
            })
        });
        assert_eq!(c.towns, before);
        assert!(!c.events().any(|e| e.kind == EventKind::Trade));
        c.diplomacy(&meadow);
        assert_eq!((c.towns[0].stone, c.towns[1].wood), (28, 28));
        assert_eq!((c.towns[0].wood, c.towns[1].stone), (6, 6));
        assert!(c.events().any(|e| e.kind == EventKind::Trade));
    }
    #[test]
    fn paired_replay_and_water_cause_different_results() {
        let run = |flood: bool| {
            let mut c = Civilizations::new(42, 64);
            c.found(Culture::Dawnfolk, 20, 20, meadow).unwrap();
            c.found(Culture::Verdant, 32, 20, meadow).unwrap();
            for tick in 1..=64 {
                let surface = |x, y| {
                    meadow(x, y).map(|mut t| {
                        if flood && x < 26 {
                            t.water_mu = 100;
                        }
                        t
                    })
                };
                c.step(tick, surface);
                let before = c.state_hash();
                c.step(tick, surface);
                assert_eq!(c.state_hash(), before);
            }
            (c.state_hash(), c.towns()[0].residents)
        };
        assert_eq!(run(false), run(false));
        assert!(run(false).1 >= 4);
        assert_eq!(run(true).1, 0);
        assert_ne!(run(false).0, run(true).0);
    }

    #[test]
    fn fort_spends_native_stocks_once_and_rejections_are_atomic() {
        let mut c = Civilizations::new(123, 64);
        let town = c.found(Culture::Stonekin, 20, 20, meadow).unwrap();
        let initial = c.state_hash();
        assert_eq!(c.build_fort(999, meadow), Err(FortError::UnknownTown));
        assert_eq!(
            c.build_fort(town, meadow),
            Err(FortError::InsufficientSupplies)
        );
        assert_eq!(c.state_hash(), initial);

        c.towns[0].wood = FORT_WOOD_COST + 3;
        c.towns[0].stone = FORT_STONE_COST + 1;
        let before = c.state_hash();
        assert_eq!(
            c.build_fort(town, |x, y| meadow(x, y).map(|cell| EntropyCell {
                water_mu: 100,
                ..cell
            })),
            Err(FortError::UnsafeSite)
        );
        assert_eq!(c.state_hash(), before);
        assert!(!c.is_fortified(town));

        for worker in &mut c.workers {
            worker.x += 2;
        }
        let absent = c.state_hash();
        assert_eq!(c.build_fort(town, meadow), Err(FortError::EmptyTown));
        assert_eq!(c.state_hash(), absent);
        c.workers[0].x -= 1;

        c.build_fort(town, meadow).unwrap();
        assert!(c.is_fortified(town));
        assert_eq!((c.towns[0].wood, c.towns[0].stone), (3, 1));
        let built = c.state_hash();
        assert_eq!(c.build_fort(town, meadow), Err(FortError::AlreadyFortified));
        assert_eq!(c.state_hash(), built);
        c.fortified[0] = false;
        assert_ne!(
            c.state_hash(),
            built,
            "flag itself is independently replay-relevant"
        );
    }

    #[test]
    fn uphill_contact_at_their_own_open_fort_hurts_less_but_can_kill() {
        fn scenario(fortified: bool, defender_x: u16) -> Civilizations {
            let mut c = Civilizations::new(7, 64);
            c.found(Culture::Stonekin, 20, 20, meadow).unwrap();
            c.found(Culture::Dawnfolk, 26, 20, meadow).unwrap();
            c.relations[0][1] = Relation::War;
            c.relations[1][0] = Relation::War;
            if fortified {
                c.towns[1].wood = FORT_WOOD_COST;
                c.towns[1].stone = FORT_STONE_COST;
                c.build_fort(2, meadow).unwrap();
            }
            c.workers[0].job = Job::Patrol;
            c.workers[0].x = defender_x - 1;
            c.workers[3].x = defender_x;
            c
        }
        let mut open = scenario(false, 25);
        let mut wall = scenario(true, 25);
        open.fight(&meadow);
        wall.fight(&meadow);
        assert!(open.workers[3].hp < wall.workers[3].hp);
        assert!(wall.workers[3].hp < 100, "cover is not invulnerability");
        for _ in 0..50 {
            if wall.workers[3].hp == 0 {
                break;
            }
            wall.fight(&meadow);
        }
        assert_eq!(wall.workers[3].hp, 0);

        let mut open_outside = scenario(false, 24);
        let mut wall_outside = scenario(true, 24);
        open_outside.fight(&meadow);
        wall_outside.fight(&meadow);
        assert_eq!(open_outside.workers[3].hp, wall_outside.workers[3].hp);
        let mut wall_inactive = scenario(true, 25);
        wall_inactive.fight(&|x, y| {
            meadow(x, y).map(|c| EntropyCell {
                burning: x == 26 && y == 20,
                ..c
            })
        });
        assert_eq!(wall_inactive.workers[3].hp, open.workers[3].hp);
    }
    #[test]
    fn wardglint_civic_owner_charges_exactly_the_confirmed_native_hit() {
        use crate::wardglint::{Outcome, Reject, Request};
        let mut civ = Civilizations::new(7, 64);
        civ.found(Culture::Stonekin, 20, 20, meadow).unwrap();
        civ.found(Culture::Dawnfolk, 26, 20, meadow).unwrap();
        civ.towns[0].wood = FORT_WOOD_COST + 4;
        civ.towns[0].stone = FORT_STONE_COST;
        civ.build_fort(1, meadow).unwrap();
        // Controlled civ fixture isolates the consumer of a real native
        // hit; does not assert these factions naturally began a war.
        civ.workers[3].x = 23;
        let (owner, hostile) = (civ.workers[0].id, civ.workers[3].id);
        let request = Request {
            town: 1,
            defender: owner,
            hostile,
        };
        let neutral = civ.state_hash();
        assert_eq!(civ.wardglint(request, meadow), Err(Reject::NotHostile));
        assert_eq!(civ.state_hash(), neutral);
        civ.relations[0][1] = Relation::War;
        civ.relations[1][0] = Relation::War;
        let before = civ.state_hash();
        let wall = |x, y| {
            meadow(x, y).map(|cell| {
                if (x, y) == (22, 20) {
                    EntropyCell {
                        material: EntropyMaterial::FirebreakStone,
                        ..cell
                    }
                } else {
                    cell
                }
            })
        };
        assert_eq!(
            civ.wardglint(request, wall),
            Err(Reject::NoHit(Outcome::Obstructed { tile: (22, 20) }))
        );
        assert_eq!(civ.state_hash(), before);
        let baseline = (civ.towns[0].wood, civ.workers[3].hp);
        let result = civ.wardglint(request, meadow).unwrap();
        assert_eq!(
            result.outcome,
            Outcome::Hit {
                victim: hostile,
                amount: 8
            }
        );
        assert_eq!(civ.towns[0].wood, baseline.0 - 1);
        assert_eq!(civ.workers[3].hp, baseline.1 - 8);
        assert!(civ
            .events()
            .any(|event| event.kind == EventKind::Strike && event.value == 8));
    }

    #[test]
    fn naval_siege_breaches_fort_returns_survivor_and_loses_weak_raider() {
        let map = |x: u16, y: u16| {
            let mut c = meadow(x, y)?;
            if (11..=15).contains(&x) && y == 16 {
                c.water_mu = 400;
            }
            Some(c)
        };
        let mut civ = Civilizations::new_with_ruleset(77, 32, crate::Ruleset::V020);
        assert_eq!(civ.found(Culture::Emberborn, 10, 16, map), Some(1));
        assert_eq!(civ.found(Culture::Verdant, 16, 16, map), Some(2));
        // Town 2 fortifies legitimately; Town 1 stocks siege supplies in unit fixture.
        civ.towns[1].wood = FORT_WOOD_COST;
        civ.towns[1].stone = FORT_STONE_COST;
        civ.build_fort(2, map).unwrap();
        assert_eq!(civ.fort_hp(2), FORT_MAX_HP);
        civ.towns[0].wood = SIEGE_WOOD * 2;
        civ.towns[0].stone = SIEGE_STONE * 2;
        civ.towns[0].food = 80;
        civ.towns[1].food = 80;
        civ.grievances[0][1] = 80;
        civ.grievances[1][0] = 80;
        civ.relations[0][1] = Relation::War;
        civ.relations[1][0] = Relation::War;

        // First siege damages the fort and surviving crew sails home.
        civ.launch_siege(1, 2, map).unwrap();
        assert_eq!(civ.towns[0].wood, SIEGE_WOOD);
        assert_eq!(civ.towns[0].stone, SIEGE_STONE);
        let crew = civ.voyages[0].passenger;
        for tick in 1..=12 {
            civ.step(tick, map);
        }
        assert!(civ.fort_hp(2) < FORT_MAX_HP);
        assert!(civ.maritime_events().any(|e| e.purpose == VoyagePurpose::Siege
            && e.passenger == crew
            && e.kind == MaritimeKind::Returned));

        // Second siege launches with a valid worker (hp >= 70) who is then worn down
        // before landing; the defender's lawful counter-strike finishes the raider and
        // breaches the fort with zero replacement or refund.
        civ.workers.iter_mut().filter(|w| w.town == 1).for_each(|w| {
            w.x = 10;
            w.y = 16;
            w.hp = 70;
        });
        civ.towns[0].food = 80;
        civ.towns[1].food = 80;
        civ.grievances[0][1] = 80;
        civ.grievances[1][0] = 80;
        civ.relations[0][1] = Relation::War;
        civ.relations[1][0] = Relation::War;
        civ.fort_hp[1] = 20;
        civ.launch_siege(1, 2, map).unwrap();
        let lost_crew = civ.voyages[0].passenger;
        civ.workers
            .iter_mut()
            .find(|w| w.id == lost_crew)
            .unwrap()
            .hp = 6;
        let residents_after_launch = civ.towns[0].residents;
        let births_before = civ
            .events()
            .filter(|e| e.town == 1 && e.kind == EventKind::Birth)
            .count();
        for tick in 13..=24 {
            civ.step(tick, map);
        }
        let births_during = civ
            .events()
            .filter(|e| e.town == 1 && e.kind == EventKind::Birth)
            .count()
            - births_before;
        assert!(!civ.is_fortified(2));
        assert_eq!(civ.fort_hp(2), 0);
        assert!(civ.maritime_events().any(|e| e.purpose == VoyagePurpose::Siege
            && e.kind == MaritimeKind::FortBreached));
        assert!(civ.maritime_events().any(|e| e.purpose == VoyagePurpose::Siege
            && e.passenger == lost_crew
            && e.kind == MaritimeKind::Lost));
        assert!(!civ.workers().iter().any(|w| w.id == lost_crew));
        assert!(civ
            .events()
            .any(|e| e.town == 1 && e.kind == EventKind::Lost && e.value == lost_crew));
        assert_eq!(
            usize::from(civ.towns[0].residents),
            usize::from(residents_after_launch) + births_during - 1
        );
        assert_eq!(civ.towns[0].wood, 0);
        assert_eq!(civ.towns[0].stone, 0);
    }
}

#[path = "civilizations_checkpoint.rs"]
mod checkpoint;
pub use checkpoint::CivicCheckpointError;

#[path = "civic_history_checkpoint.rs"]
mod civic_history_checkpoint;
pub use civic_history_checkpoint::{CivicHistoryError, MAX_CIVIC_HISTORY_BYTES};

#[path = "land_caravans.rs"]
mod land_caravans;
use land_caravans::LandCaravans;
pub use land_caravans::{Caravan, CaravanError, CaravanEvent, CaravanEventKind, Cargo};

#[path = "civilizations_migrant_custody.rs"]
mod migrant_custody;
pub use migrant_custody::{
    MigrationError, MigrationPhase, MigrationStatus, MIGRATION_FOOD, MIGRATION_WOOD,
};

#[cfg(any(test, feature = "private-durable-preview"))]
#[path = "staged_civic_v020.rs"]
mod staged_civic_v020;
