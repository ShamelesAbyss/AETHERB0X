//! App-owned creature identity plus a separate ETHELIA reference ecology lab.
//! Reference guild populations are not the game world's individual population.
use crate::trait_cards::TraitCard;
use eidolith::{
    aegis_governor::AegisProfile,
    entropy::{EntropyCell, EntropyMaterial},
    hereditas::{CrossoverMode, MutationPolicy},
};
use eidolith_ethelia::{
    blueprint::{
        AfflictionProfile, CreatureBlueprint, DevelopmentalStage, DietKind, DiscoveryTuning,
        ExpressedOrganism, RegionalEnvironment, ETH1_RECORD_BYTES,
    },
    ecosystem_sim::{EcosystemRegime, EtheliaEcosystemWorld, SimLodLevel},
    taxonomy::{mix64, BodyPlan, EtheliaSeedKey, KingdomId},
};
use std::collections::BTreeMap;

mod ecology;
mod tracks;
pub use tracks::HabitatSigns;

pub const MAX_INDIVIDUALS: usize = 96;
const MAX_TILE_WILDLIFE: usize = 3;
const LEGACY_RECORD: usize = 5 + ETH1_RECORD_BYTES;
const LEGACY_HEADER: usize = 24;
const RECORD: usize = LEGACY_RECORD + 5;
const AFFLICTED_RECORD: usize = RECORD + 4;
const IMPORT_RECORD: usize = AFFLICTED_RECORD + 8;
const IMPORT_RECEIPT: usize = 16;
const MAX_IMPORTS: usize = MAX_INDIVIDUALS;
const HEADER: usize = LEGACY_HEADER + 8 + 6 * 4;
const MAX_ENERGY: u16 = 1000;
const MAX_HEALTH: u8 = 100;
type Tile = (u16, u16);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Kind {
    VerdantStag,
    LanternMycelith,
    AbyssShoal,
    CrystalGrazer,
    AetherDrift,
    GloomStalker,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Self::VerdantStag,
        Self::LanternMycelith,
        Self::AbyssShoal,
        Self::CrystalGrazer,
        Self::AetherDrift,
        Self::GloomStalker,
    ];

    pub fn from_byte(v: u8) -> Option<Self> {
        Self::ALL.get(usize::from(v)).copied()
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::VerdantStag => "Verdant Stag",
            Self::LanternMycelith => "Lantern Mycelith",
            Self::AbyssShoal => "Abyss Shoal",
            Self::CrystalGrazer => "Crystal Grazer",
            Self::AetherDrift => "Aether Drift",
            Self::GloomStalker => "Gloom Stalker",
        }
    }

    pub const fn template(self) -> (KingdomId, BodyPlan, DietKind) {
        use BodyPlan::*;
        use KingdomId::*;
        match self {
            Self::VerdantStag => (VerdantWoodlands, CervidQuadruped, DietKind::Herbivore),
            Self::LanternMycelith => (
                BioluminescentFungal,
                MyceloidBiped,
                DietKind::MycoCultivator,
            ),
            Self::AbyssShoal => (OceanicAbyssal, AquaticPelagic, DietKind::Herbivore),
            Self::CrystalGrazer => (
                CrystallineCaverns,
                CrystallineConstruct,
                DietKind::Lithovore,
            ),
            Self::AetherDrift => (CelestialFloating, AerostatMedusa, DietKind::SolarResonator),
            Self::GloomStalker => (CorruptedAfflicted, OctopodArachnid, DietKind::Predator),
        }
    }

    pub fn suitable(self, cell: EntropyCell) -> bool {
        if !cell.material.is_solid()
            || cell.burning
            || cell.lava_mu > 0
            || !(-500..=550).contains(&cell.temp_d10)
        {
            return false;
        }
        let rich = matches!(
            cell.material,
            EntropyMaterial::Soil | EntropyMaterial::Timber
        );
        let rock = cell.material.is_foundation() || cell.material == EntropyMaterial::Rubble;
        match self {
            Self::AbyssShoal => cell.water_mu >= 200 && cell.ice_mu < 100,
            Self::AetherDrift => cell.water_mu <= 80,
            Self::CrystalGrazer => rock && cell.water_mu <= 80,
            Self::LanternMycelith => rich && cell.soil_moisture_mu >= 300 && cell.water_mu <= 80,
            Self::VerdantStag => rich && cell.vegetation_mu >= 100 && cell.water_mu <= 80,
            Self::GloomStalker => (rich || rock) && cell.water_mu <= 80,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BestiaryError {
    Bounds,
    Unsuitable,
    Occupied,
    Capacity,
    MissingParent,
    IncompatibleParents,
    InvalidGenome,
    InvalidTrait,
    DuplicateImport,
    ImportLimit,
    Immune,
    MissingIndividual,
    UnsupportedTaxon,
    IneligibleUplift,
    UpliftNotReady,
    InvalidSnapshot,
    InvalidMigration,
    LabLimit,
}

impl std::fmt::Display for BestiaryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for BestiaryError {}

/// Original fictional interventions, unrelated to real-world biological effects.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum AfflictionEffect {
    PrismBind = 0,
    LanternSurge = 1,
    Clear = 2,
    Wardlight = 3,
    Dreamhold = 4,
}

impl AfflictionEffect {
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0 => Some(Self::PrismBind),
            1 => Some(Self::LanternSurge),
            2 => Some(Self::Clear),
            3 => Some(Self::Wardlight),
            4 => Some(Self::Dreamhold),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::PrismBind => "Prism Bind",
            Self::LanternSurge => "Lantern Surge",
            Self::Clear => "Clear Enchantment",
            Self::Wardlight => "Wardlight",
            Self::Dreamhold => "Dreamhold",
        }
    }

    fn profile(self) -> Option<AfflictionProfile> {
        match self {
            Self::PrismBind => Some(AfflictionProfile::PRISM_BLIGHT),
            Self::LanternSurge => Some(AfflictionProfile::SPORE_OVERBLOOM),
            Self::Clear => None,
            Self::Wardlight => Some(AfflictionProfile::PRISM_BLIGHT),
            Self::Dreamhold => Some(AfflictionProfile::HOLLOW_MIRE),
        }
    }

    fn direct_duration(self) -> u8 {
        match self {
            Self::PrismBind => 32,
            Self::LanternSurge => 24,
            Self::Clear => 0,
            Self::Wardlight => 20,
            Self::Dreamhold => 16,
        }
    }

    fn eligible(self, target: Kind) -> bool {
        match self {
            Self::PrismBind => target != Kind::CrystalGrazer,
            Self::Wardlight => matches!(target, Kind::VerdantStag | Kind::LanternMycelith),
            Self::Dreamhold => target != Kind::GloomStalker,
            _ => true,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AfflictionStatus {
    pub effect: AfflictionEffect,
    pub remaining_ticks: u8,
    base_profile: u8,
    echo_pending: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AfflictionContact {
    pub source: u64,
    pub target: u64,
    pub effect: AfflictionEffect,
}

/// Read-only support for a fictional civilization charter. Does not identify
/// the individual as a citizen or allocate a settlement.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UpliftCandidate {
    pub id: u64,
    pub kind: Kind,
    pub lineage_id: u64,
    pub intelligence_tier: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Individual {
    pub id: u64,
    pub kind: Kind,
    pub x: u16,
    pub y: u16,
    pub age_ticks: u16,
    pub energy: u16,
    pub health: u8,
    affliction: Option<AfflictionStatus>,
    expressed: ExpressedOrganism,
}

impl Individual {
    pub fn organism(&self) -> &ExpressedOrganism {
        &self.expressed
    }

    pub fn affliction(&self) -> Option<AfflictionStatus> {
        self.affliction
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bestiary {
    last_tick: u64,
    losses: [u32; 6],
    seed: u64,
    side: u16,
    next_id: u64,
    entries: BTreeMap<u64, Individual>,
    // Durable even after an imported actor dies. Local ID -> source lineage.
    imports: BTreeMap<u64, u64>,
    // Derived from the enclosing world law and live positions. Neither the
    // spatial index nor the drained terrain exchange belongs in ABG records.
    sites: Option<BTreeMap<Tile, usize>>,
    exchange: Vec<(u16, u16, i16)>,
}

impl Bestiary {
    pub fn new(seed: u64, side: u16) -> Self {
        Self::for_world(seed, side, false)
    }

    pub fn for_world(seed: u64, side: u16, forged: bool) -> Self {
        Self {
            sites: forged.then(BTreeMap::new),
            exchange: Vec::new(),
            last_tick: 0,
            losses: [0; 6],
            seed,
            side,
            next_id: 1,
            entries: BTreeMap::new(),
            imports: BTreeMap::new(),
        }
    }

    pub fn individuals(&self) -> impl ExactSizeIterator<Item = &Individual> {
        self.entries.values()
    }
    pub fn get(&self, id: u64) -> Option<&Individual> {
        self.entries.get(&id)
    }

    /// Edit one explicitly permitted fictional ETHELIA trait in place.
    /// Stable AETHERB0X trait slots; the first three keep their original meaning.
    pub fn edit_trait(&mut self, id: u64, slot: u8, permille: u16) -> Result<(), BestiaryError> {
        if permille > 1000 {
            return Err(BestiaryError::InvalidTrait);
        }
        let field =
            crate::trait_book::TraitSlot::from_byte(slot).ok_or(BestiaryError::InvalidTrait)?;
        let i = self
            .entries
            .get_mut(&id)
            .ok_or(BestiaryError::MissingIndividual)?;
        let card = TraitCard::from_blueprint(&i.expressed.blueprint)
            .map_err(|_| BestiaryError::InvalidGenome)?;
        let edited = crate::trait_book::edit_permille(&card, field, permille)
            .map_err(|_| BestiaryError::InvalidTrait)?;
        let reexpressed = express_kind(i.kind, edited.blueprint().clone())?;
        i.expressed = reexpressed;
        Ok(())
    }

    /// Same ID, lineage, age, and vitals. Recasting replaces the spell timer,
    /// never the creature's original profile to which it will eventually revert.
    pub fn cast_affliction(
        &mut self,
        id: u64,
        effect: AfflictionEffect,
    ) -> Result<(), BestiaryError> {
        let creature = self
            .entries
            .get_mut(&id)
            .ok_or(BestiaryError::MissingIndividual)?;
        if effect == AfflictionEffect::Clear {
            return clear_affliction(creature);
        }
        install_affliction(
            creature,
            effect,
            effect.direct_duration(),
            effect == AfflictionEffect::PrismBind,
        )
    }

    /// Move an actual donor into one cardinally adjacent suitable tile.
    /// Unlike spawning, this preserves its original identity and the total
    /// population. The caller must pass the authoritative destination cell.
    pub fn relocate(
        &mut self,
        id: u64,
        x: u16,
        y: u16,
        cell: EntropyCell,
    ) -> Result<(), BestiaryError> {
        if x >= self.side || y >= self.side {
            return Err(BestiaryError::Bounds);
        }
        let c = self
            .entries
            .get(&id)
            .ok_or(BestiaryError::MissingIndividual)?;
        if u32::from(c.x.abs_diff(x)) + u32::from(c.y.abs_diff(y)) != 1 {
            return Err(BestiaryError::InvalidMigration);
        }
        if !c.kind.suitable(cell) {
            return Err(BestiaryError::Unsuitable);
        }
        if self.density((x, y)) >= MAX_TILE_WILDLIFE {
            return Err(BestiaryError::Occupied);
        }
        let c = self.entries.get_mut(&id).expect("validated donor");
        if let Some(sites) = &mut self.sites {
            let old = (c.x, c.y);
            let count = sites.get_mut(&old).expect("indexed donor");
            *count -= 1;
            if *count == 0 {
                sites.remove(&old);
            }
            *sites.entry((x, y)).or_default() += 1;
        }
        (c.x, c.y) = (x, y);
        Ok(())
    }

    /// App-local eligibility for the supported Myceloid charter pattern.
    /// Civilization creation, costs, and one-time charter ownership are
    /// separate World rules. This check is expressly non-mutating.
    pub fn can_uplift(
        &self,
        id: u64,
        x: u16,
        y: u16,
        cell: EntropyCell,
    ) -> Result<UpliftCandidate, BestiaryError> {
        if x >= self.side || y >= self.side {
            return Err(BestiaryError::Bounds);
        }
        let c = self
            .entries
            .get(&id)
            .ok_or(BestiaryError::MissingIndividual)?;
        let org = c.organism();
        if (c.x, c.y) != (x, y) || !c.kind.suitable(cell) || thermal_quality(c, cell) == 0 {
            return Err(BestiaryError::Unsuitable);
        }
        if org.blueprint.plan != BodyPlan::MyceloidBiped || org.intelligence_tier < 1 {
            return Err(BestiaryError::IneligibleUplift);
        }
        if c.age_ticks < 120
            || c.health < 75
            || c.energy < 400
            || c.affliction.is_some()
            || !matches!(
                org.blueprint.stage,
                DevelopmentalStage::MatureAdult | DevelopmentalStage::Elder
            )
        {
            return Err(BestiaryError::UpliftNotReady);
        }
        Ok(UpliftCandidate {
            id,
            kind: c.kind,
            lineage_id: org.blueprint.genome.lineage_id.0,
            intelligence_tier: org.intelligence_tier,
        })
    }

    fn check_site(
        &self,
        kind: Kind,
        x: u16,
        y: u16,
        cell: EntropyCell,
    ) -> Result<(), BestiaryError> {
        if x >= self.side || y >= self.side {
            return Err(BestiaryError::Bounds);
        }
        if self.entries.len() >= self.capacity() || self.next_id == u64::MAX {
            return Err(BestiaryError::Capacity);
        }
        if !kind.suitable(cell) {
            return Err(BestiaryError::Unsuitable);
        }
        if self.density((x, y)) >= MAX_TILE_WILDLIFE {
            return Err(BestiaryError::Occupied);
        }
        Ok(())
    }

    pub fn spawn(
        &mut self,
        kind: Kind,
        x: u16,
        y: u16,
        cell: EntropyCell,
    ) -> Result<u64, BestiaryError> {
        self.check_site(kind, x, y, cell)?;
        let (kingdom, plan, _) = kind.template();
        let key = EtheliaSeedKey::for_species(
            self.seed,
            i32::from(x / 16),
            i32::from(y / 16),
            kind as u32,
        )
        .for_individual(self.next_id);
        let env = RegionalEnvironment {
            temp_c: f32::from(cell.temp_d10) * 0.1,
            moisture: (f32::from(cell.soil_moisture_mu) / 1000.0).clamp(0.0, 1.0),
            light_level: if cell.water_mu >= 200 { 0.38 } else { 0.78 },
            crystal_density: if cell.material.is_foundation() {
                0.72
            } else {
                0.05
            },
            gravity_g: 1.0,
        };
        let bp = CreatureBlueprint::generate(
            key,
            kingdom,
            plan,
            DevelopmentalStage::MatureAdult,
            env,
            DiscoveryTuning::default(),
            None,
        );
        if self.last_tick == 0 && self.sites.is_some() {
            let mut bp = bp;
            let lineage = bp.genome.lineage_id.0;
            let age = ecology::founding_age(self.seed, self.next_id, lineage);
            bp.stage = age_stage(age, lineage_lifespan(lineage));
            let id = self.insert_new(kind, x, y, bp)?;
            self.entries
                .get_mut(&id)
                .expect("inserted founder")
                .age_ticks = age;
            return Ok(id);
        }
        self.insert_new(kind, x, y, bp)
    }

    /// Admit one portable specimen from another world without rewriting its
    /// Ethelia key, genome or birth lineage. The app assigns a new local actor
    /// ID and stage-appropriate starting vitals; ETH1 is not a live-vitals save.
    pub fn import_eth1(
        &mut self,
        bytes: &[u8],
        x: u16,
        y: u16,
        cell: EntropyCell,
    ) -> Result<u64, BestiaryError> {
        if bytes.len() != ETH1_RECORD_BYTES {
            return Err(BestiaryError::InvalidGenome);
        }
        let bp = CreatureBlueprint::from_compact_bytes(bytes)
            .map_err(|_| BestiaryError::InvalidGenome)?;
        if bp.to_compact_bytes() != bytes {
            return Err(BestiaryError::InvalidGenome);
        }
        let kind = u8::try_from(bp.key.species_ordinal)
            .ok()
            .and_then(Kind::from_byte)
            .ok_or(BestiaryError::UnsupportedTaxon)?;
        validate_import(kind, &bp, self.seed)?;
        let lineage = bp.genome.lineage_id.0;
        if self.imports.values().any(|&seen| seen == lineage)
            || self
                .entries
                .values()
                .any(|c| c.organism().blueprint.genome.lineage_id.0 == lineage)
        {
            return Err(BestiaryError::DuplicateImport);
        }
        if self.imports.len() >= MAX_IMPORTS {
            return Err(BestiaryError::ImportLimit);
        }
        self.check_site(kind, x, y, cell)?;
        let expressed = express_kind(kind, bp)?;
        let optimum = (expressed.thermal_optimum_c * 10.0).round() as i32;
        if (i32::from(cell.temp_d10) - optimum).abs() >= 230 {
            return Err(BestiaryError::Unsuitable);
        }
        let age_ticks = if expressed.blueprint.stage == DevelopmentalStage::Elder {
            lineage_lifespan(lineage) - 120
        } else {
            starting_age(expressed.blueprint.stage)
        };
        let id = self.insert_expressed(kind, x, y, expressed, age_ticks);
        self.imports.insert(id, lineage);
        Ok(id)
    }

    pub fn breed(
        &mut self,
        a: u64,
        b: u64,
        x: u16,
        y: u16,
        cell: EntropyCell,
    ) -> Result<u64, BestiaryError> {
        let a = self.get(a).ok_or(BestiaryError::MissingParent)?;
        let b = self.get(b).ok_or(BestiaryError::MissingParent)?;
        let (pa, pb) = (&a.expressed.blueprint, &b.expressed.blueprint);
        if pa.genome.lineage_id == pb.genome.lineage_id
            || a.kind != b.kind
            || pa.key.species_id_code() != pb.key.species_id_code()
            || pa.stage != DevelopmentalStage::MatureAdult
            || pb.stage != DevelopmentalStage::MatureAdult
            || pa.genome.parent_a == Some(pb.genome.lineage_id)
            || pa.genome.parent_b == Some(pb.genome.lineage_id)
            || pb.genome.parent_a == Some(pa.genome.lineage_id)
            || pb.genome.parent_b == Some(pa.genome.lineage_id)
        {
            return Err(BestiaryError::IncompatibleParents);
        }
        if u32::from(a.x.abs_diff(x)) + u32::from(a.y.abs_diff(y)) > 2
            || u32::from(b.x.abs_diff(x)) + u32::from(b.y.abs_diff(y)) > 2
        {
            return Err(BestiaryError::Bounds);
        }
        let parents = [a.id, b.id];
        if self.sites.is_some() && a.energy.min(b.energy) < ecology::PARENT_COST {
            return Err(BestiaryError::IncompatibleParents);
        }
        let kind = a.kind;
        // A timed magical overlay is never inherited. Recombine underlying
        // blueprints (including any naturally generated canonical profile).
        let mut pa = pa.clone();
        let mut pb = pb.clone();
        if let Some(state) = a.affliction {
            pa.affliction = AfflictionProfile::from_code(state.base_profile)
                .ok_or(BestiaryError::InvalidGenome)?;
        }
        if let Some(state) = b.affliction {
            pb.affliction = AfflictionProfile::from_code(state.base_profile)
                .ok_or(BestiaryError::InvalidGenome)?;
        }
        self.check_site(kind, x, y, cell)?;
        let child = CreatureBlueprint::recombine_v2(
            &pa,
            &pb,
            EtheliaSeedKey {
                world_seed: self.seed,
                ..pa.key
            }
            .for_individual(self.next_id),
            DevelopmentalStage::Hatchling,
            CrossoverMode::Uniform,
            MutationPolicy {
                mutate_neural: false,
                ..MutationPolicy::default()
            },
            self.next_id,
        )
        .map_err(|_| BestiaryError::InvalidGenome)?;
        let id = self.insert_new(kind, x, y, child)?;
        if self.sites.is_some() {
            for parent in parents {
                self.entries
                    .get_mut(&parent)
                    .expect("validated parent")
                    .energy -= ecology::PARENT_COST;
            }
        }
        Ok(id)
    }

    fn insert_new(
        &mut self,
        kind: Kind,
        x: u16,
        y: u16,
        bp: CreatureBlueprint,
    ) -> Result<u64, BestiaryError> {
        if self
            .imports
            .values()
            .any(|&seen| seen == bp.genome.lineage_id.0)
        {
            return Err(BestiaryError::DuplicateImport);
        }
        let expressed = express_kind(kind, bp)?;
        let age_ticks = starting_age(expressed.blueprint.stage);
        Ok(self.insert_expressed(kind, x, y, expressed, age_ticks))
    }

    fn insert_expressed(
        &mut self,
        kind: Kind,
        x: u16,
        y: u16,
        expressed: ExpressedOrganism,
        age_ticks: u16,
    ) -> u64 {
        let id = self.next_id;
        self.entries.insert(
            id,
            Individual {
                id,
                kind,
                x,
                y,
                expressed,
                age_ticks,
                energy: 640,
                health: MAX_HEALTH,
                affliction: None,
            },
        );
        if let Some(sites) = &mut self.sites {
            *sites.entry((x, y)).or_default() += 1;
        }
        self.next_id += 1;
        id
    }

    pub fn losses(&self, kind: Kind) -> u32 {
        self.losses[kind as usize]
    }

    /// One authoritative world step. A previously processed tick is ignored.
    /// No terrain stock is written by this adapter. Habitat support is a
    /// bounded metabolic credit; predation removes an actual game Individual.
    pub fn step(
        &mut self,
        tick: u64,
        mut lookup: impl FnMut(u16, u16) -> Option<EntropyCell>,
    ) -> StepReport {
        let mut report = StepReport::default();
        if tick <= self.last_tick {
            return report;
        }
        self.last_tick = tick;
        let seed = self.seed;
        let side = self.side;
        let forged = self.sites.is_some();
        let mut habitat = forged.then(|| ecology::Habitat::new(self));
        let mut occupied = self.sites.take().unwrap_or_default();
        let mut before = [0usize; 6];
        for c in self.entries.values() {
            if !forged {
                *occupied.entry((c.x, c.y)).or_default() += 1;
            }
            before[c.kind as usize] += 1;
        }
        let mut dead = BTreeMap::<u64, DeathCause>::new();
        for c in self.entries.values_mut() {
            c.age_ticks = c.age_ticks.saturating_add(1);
            if c.age_ticks >= lifespan(c) {
                dead.insert(c.id, DeathCause::Age);
                continue;
            }
            let original = (c.x, c.y);
            let current = lookup(c.x, c.y);
            let safe = current.is_some_and(|cell| traversable(c.kind, cell));
            let rng = mix64(seed ^ 0xee20_06a8_b33e_dc73 ^ mix64(c.id) ^ mix64(tick));
            let cadence = (4.1 - c.expressed.stride_freq_hz).ceil().clamp(1.0, 4.0) as u64;
            let effect = c.affliction.map(|state| state.effect);
            let cadence = match effect {
                Some(AfflictionEffect::PrismBind) => cadence + 2,
                Some(AfflictionEffect::LanternSurge) => cadence.saturating_sub(1).max(1),
                _ => cadence,
            };
            let resting = effect == Some(AfflictionEffect::Dreamhold);
            if !safe || (!resting && (tick.wrapping_add(c.id) % cadence) == 0) {
                let best = neighbors(original, side)
                    .into_iter()
                    .flatten()
                    .enumerate()
                    .filter(|(_, p)| occupied.get(p).copied().unwrap_or(0) < MAX_TILE_WILDLIFE)
                    .filter_map(|(n, p)| {
                        let cell = lookup(p.0, p.1)?;
                        if !traversable(c.kind, cell) {
                            return None;
                        }
                        let comfort = thermal_quality(c, cell);
                        let food = if let Some(habitat) = &habitat {
                            habitat.appeal(c, p, cell, tick)
                        } else if c.energy < 740 {
                            i32::from(habitat_credit(c, cell, tick)) * 2
                        } else {
                            0
                        };
                        let jitter = (mix64(rng ^ n as u64) % 29) as i32;
                        Some((comfort + food + jitter, p, cell))
                    })
                    .max_by_key(|(score, p, _)| (*score, std::cmp::Reverse(*p)));
                let best = best.filter(|&(score, _, _)| match (&habitat, current) {
                    (Some(habitat), Some(cell)) if safe => {
                        let hold = thermal_quality(c, cell)
                            + habitat.appeal(c, original, cell, tick)
                            + (mix64(rng ^ 0xb45d) % 29) as i32;
                        score > hold
                    }
                    _ => true,
                });
                if let Some((_, p, _)) = best {
                    if let Some(count) = occupied.get_mut(&original) {
                        *count -= 1;
                    }
                    *occupied.entry(p).or_default() += 1;
                    (c.x, c.y) = p;
                    report.moved += 1;
                }
            }
            let now = if (c.x, c.y) == original {
                current
            } else {
                lookup(c.x, c.y)
            };
            let unsafe_cell = !now.is_some_and(|cell| traversable(c.kind, cell));
            let cost = if unsafe_cell {
                46
            } else if resting {
                4 + (c.expressed.body_scale * 3.0) as u16
            } else {
                8 + (c.expressed.body_scale * 3.0) as u16
                    + if effect == Some(AfflictionEffect::PrismBind) {
                        8
                    } else {
                        0
                    }
            };
            c.energy = c.energy.saturating_sub(cost);
            if let Some(cell) = now {
                let warmth = thermal_quality(c, cell);
                if !unsafe_cell && warmth > 0 && (mix64(rng ^ 0x2a3c_0891) % 3) == 0 {
                    let energy = habitat_credit(c, cell, tick);
                    if energy > 0 && c.energy < MAX_ENERGY {
                        let energy = habitat.as_mut().map_or(energy, |h| h.feed(c, cell, energy));
                        if energy > 0 {
                            c.energy = c.energy.saturating_add(energy).min(MAX_ENERGY);
                            report.habitat_fed += 1;
                        }
                    }
                }
            }
            if unsafe_cell {
                c.health = c.health.saturating_sub(9);
                if c.health == 0 {
                    dead.insert(c.id, DeathCause::Hazard);
                }
            } else if c.energy == 0 && c.kind != Kind::GloomStalker {
                c.health = c.health.saturating_sub(6);
                if c.health == 0 {
                    dead.insert(c.id, DeathCause::Starvation);
                }
            } else if c.energy >= 550 && tick % 8 == 0 {
                c.health = c.health.saturating_add(1).min(MAX_HEALTH);
            }
            let stage = age_stage(c.age_ticks, lifespan(c));
            if stage != c.expressed.blueprint.stage {
                let mut bp = c.expressed.blueprint.clone();
                bp.stage = stage;
                c.expressed = ExpressedOrganism::from_blueprint(bp);
            }
        }

        // Only same-tile or cardinal contact; no teleport or attacking through
        // a flooded barrier. Each neighbor has at most MAX_TILE_WILDLIFE entries.
        let mut tiles = BTreeMap::<Tile, Vec<u64>>::new();
        for c in self.entries.values() {
            if !dead.contains_key(&c.id) {
                tiles.entry((c.x, c.y)).or_default().push(c.id);
            }
        }
        let predators: Vec<u64> = self
            .entries
            .values()
            .filter(|c| c.kind == Kind::GloomStalker)
            .map(|c| c.id)
            .collect();
        for id in predators {
            if dead.contains_key(&id) {
                continue;
            }
            let c = &self.entries[&id];
            let pos = (c.x, c.y);
            let can_hunt = c.energy <= if forged { 420 } else { 780 }
                && lookup(pos.0, pos.1).is_some_and(|cell| traversable(c.kind, cell));
            if can_hunt {
                let prey = std::iter::once(pos)
                    .chain(neighbors(pos, side).into_iter().flatten())
                    .filter(|&(x, y)| {
                        lookup(x, y).is_some_and(|cell| traversable(Kind::GloomStalker, cell))
                    })
                    .flat_map(|p| tiles.get(&p).into_iter().flatten().copied())
                    .find(|p| {
                        *p != id
                            && !dead.contains_key(p)
                            && matches!(
                                self.entries[p].kind,
                                Kind::VerdantStag | Kind::LanternMycelith
                            )
                    });
                if let Some(prey) = prey {
                    let warded = self.entries[&prey]
                        .affliction
                        .is_some_and(|a| a.effect == AfflictionEffect::Wardlight);
                    if warded {
                        clear_affliction(self.entries.get_mut(&prey).expect("selected prey"))
                            .expect("locally validated base profile and taxon");
                        report.ward_blocks += 1;
                    } else {
                        dead.insert(prey, DeathCause::Predation { id });
                        let credit = if forged {
                            200 + self.entries[&prey].energy / 2
                        } else {
                            360
                        };
                        self.entries.get_mut(&id).unwrap().energy =
                            (c.energy + credit).min(MAX_ENERGY);
                        report.hunted += 1;
                    }
                }
            }
            let c = self.entries.get_mut(&id).unwrap();
            if c.energy == 0 {
                c.health = c.health.saturating_sub(6);
                if c.health == 0 {
                    dead.insert(id, DeathCause::Starvation);
                }
            }
        }
        let mut contacts = Vec::new();
        for c in self.entries.values() {
            if dead.contains_key(&c.id)
                || !c.affliction.is_some_and(|a| {
                    a.effect == AfflictionEffect::PrismBind
                        && a.remaining_ticks == 24
                        && a.echo_pending
                })
                || !lookup(c.x, c.y).is_some_and(|cell| traversable(c.kind, cell))
            {
                continue;
            }
            let target = neighbors((c.x, c.y), side)
                .into_iter()
                .flatten()
                .filter_map(|p| Some((p, lookup(p.0, p.1)?)))
                .filter(|(_, cell)| traversable(c.kind, *cell))
                .flat_map(|(p, cell)| {
                    tiles
                        .get(&p)
                        .into_iter()
                        .flatten()
                        .map(move |&id| (id, cell))
                })
                .filter(|(id, cell)| {
                    !dead.contains_key(id)
                        && self.entries.get(id).is_some_and(|t| {
                            t.kind != Kind::CrystalGrazer
                                && t.affliction.is_none()
                                && traversable(t.kind, *cell)
                        })
                })
                .min_by_key(|(id, _)| {
                    (
                        mix64(seed ^ 0x0af1_6e0a ^ c.id ^ mix64(*id) ^ mix64(tick)),
                        *id,
                    )
                });
            if let Some((target, _)) = target {
                contacts.push((c.id, target));
            }
        }
        for c in self.entries.values_mut() {
            if let Some(a) = &mut c.affliction {
                if a.remaining_ticks == 24 {
                    a.echo_pending = false;
                }
                a.remaining_ticks -= 1;
                if a.remaining_ticks == 0 {
                    clear_affliction(c).expect("locally validated base profile and taxon");
                }
            }
        }
        for (source, target) in contacts {
            let t = self.entries.get_mut(&target).expect("existing contact");
            if t.affliction.is_none()
                && install_affliction(t, AfflictionEffect::PrismBind, 12, false).is_ok()
            {
                report.affliction_contacts.push(AfflictionContact {
                    source,
                    target,
                    effect: AfflictionEffect::PrismBind,
                });
            }
        }
        for (id, cause) in dead {
            let c = self.entries.remove(&id).expect("queued living record");
            if let Some(habitat) = &mut habitat {
                *occupied.get_mut(&(c.x, c.y)).expect("indexed loss") -= 1;
                habitat.recycle(&c, cause, lookup(c.x, c.y));
            }
            let losses = &mut self.losses[c.kind as usize];
            *losses = losses.saturating_add(1);
            report.deaths.push(Death {
                id,
                kind: c.kind,
                cause,
            });
        }
        if let Some(habitat) = habitat {
            occupied.retain(|_, count| *count > 0);
            self.sites = Some(occupied);
            self.reproduction(tick, &tiles, &habitat, &mut lookup, &mut report);
            self.exchange = habitat.finish();
        }
        for kind in Kind::ALL {
            if before[kind as usize] > 0 && !self.entries.values().any(|i| i.kind == kind) {
                report.extinctions.push(kind);
            }
        }
        report
    }

    /// ABG2 stores a deterministic tick, cumulative per-kind losses and each
    /// individual's age, energy and health alongside canonical ETH1.
    /// ABG1 remains readable with its stage's default vitals.
    pub fn encode(&self) -> Vec<u8> {
        let timed = self.entries.values().any(|i| i.affliction.is_some());
        let imported = !self.imports.is_empty();
        let (magic, width) = if imported {
            (b"ABG4", IMPORT_RECORD)
        } else if timed {
            (b"ABG3", AFFLICTED_RECORD)
        } else {
            (b"ABG2", RECORD)
        };
        let mut out = Vec::with_capacity(
            HEADER + width * self.entries.len() + self.imports.len() * IMPORT_RECEIPT,
        );
        out.extend_from_slice(magic);
        out.extend_from_slice(&self.seed.to_le_bytes());
        out.extend_from_slice(&self.side.to_le_bytes());
        out.extend_from_slice(&self.next_id.to_le_bytes());
        out.extend_from_slice(&(self.entries.len() as u16).to_le_bytes());
        out.extend_from_slice(&self.last_tick.to_le_bytes());
        for count in self.losses {
            out.extend_from_slice(&count.to_le_bytes());
        }
        for i in self.entries.values() {
            out.push(i.kind as u8);
            out.extend_from_slice(&i.x.to_le_bytes());
            out.extend_from_slice(&i.y.to_le_bytes());
            out.extend_from_slice(&i.expressed.blueprint.to_compact_bytes());
            out.extend_from_slice(&i.age_ticks.to_le_bytes());
            out.extend_from_slice(&i.energy.to_le_bytes());
            out.push(i.health);
            if timed || imported {
                if let Some(a) = i.affliction {
                    out.extend_from_slice(&[
                        a.effect as u8 + 1,
                        a.remaining_ticks,
                        a.base_profile,
                        u8::from(a.echo_pending),
                    ]);
                } else {
                    out.extend_from_slice(&[0; 4]);
                }
            }
            if imported {
                out.extend_from_slice(&i.id.to_le_bytes());
            }
        }
        for (&id, &lineage) in &self.imports {
            out.extend_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&lineage.to_le_bytes());
        }
        out
    }

    pub fn decode(bytes: &[u8], seed: u64, side: u16) -> Result<Self, BestiaryError> {
        Self::decode_world(bytes, seed, side, false)
    }

    pub fn decode_world(
        bytes: &[u8],
        seed: u64,
        side: u16,
        forged: bool,
    ) -> Result<Self, BestiaryError> {
        let limit = ecology::capacity(side, forged);
        let invalid = BestiaryError::InvalidSnapshot;
        if bytes.len() < LEGACY_HEADER
            || bytes.len() > HEADER + limit * IMPORT_RECORD + MAX_IMPORTS * IMPORT_RECEIPT
            || u64::from_le_bytes(bytes[4..12].try_into().map_err(|_| invalid)?) != seed
            || u16::from_le_bytes(bytes[12..14].try_into().map_err(|_| invalid)?) != side
            || (!(16..=128).contains(&side) && side != 256)
        {
            return Err(invalid);
        }
        let (header, width) = match &bytes[..4] {
            b"ABG1" => (LEGACY_HEADER, LEGACY_RECORD),
            b"ABG2" => (HEADER, RECORD),
            b"ABG3" => (HEADER, AFFLICTED_RECORD),
            b"ABG4" => (HEADER, IMPORT_RECORD),
            _ => return Err(invalid),
        };
        let next = u64::from_le_bytes(bytes[14..22].try_into().map_err(|_| invalid)?);
        let count = usize::from(u16::from_le_bytes(
            bytes[22..24].try_into().map_err(|_| invalid)?,
        ));
        let rows_end = header + count * width;
        if next == 0 || count > limit || bytes.len() < rows_end {
            return Err(invalid);
        }
        let mut bank = Self::for_world(seed, side, forged);
        let trailer = &bytes[rows_end..];
        if width == IMPORT_RECORD {
            if trailer.is_empty()
                || trailer.len() % IMPORT_RECEIPT != 0
                || trailer.len() / IMPORT_RECEIPT > MAX_IMPORTS
            {
                return Err(invalid);
            }
            let mut prior = 0;
            for receipt in trailer.chunks_exact(IMPORT_RECEIPT) {
                let id = u64::from_le_bytes(receipt[..8].try_into().map_err(|_| invalid)?);
                let lineage = u64::from_le_bytes(receipt[8..].try_into().map_err(|_| invalid)?);
                if id <= prior || id >= next || bank.imports.values().any(|&seen| seen == lineage) {
                    return Err(invalid);
                }
                bank.imports.insert(id, lineage);
                prior = id;
            }
        } else if !trailer.is_empty() {
            return Err(invalid);
        }
        if header == HEADER {
            bank.last_tick = u64::from_le_bytes(bytes[24..32].try_into().map_err(|_| invalid)?);
            for (i, record) in bytes[32..HEADER].chunks_exact(4).enumerate() {
                bank.losses[i] = u32::from_le_bytes(record.try_into().map_err(|_| invalid)?);
            }
            if bank
                .losses
                .iter()
                .map(|&n| u64::from(n))
                .sum::<u64>()
                .saturating_add(count as u64)
                >= next
            {
                return Err(invalid);
            }
        }
        let mut prev = 0;
        let mut occupancy = BTreeMap::new();
        for record in bytes[header..rows_end].chunks_exact(width) {
            let kind = Kind::from_byte(record[0]).ok_or(invalid)?;
            let x = u16::from_le_bytes([record[1], record[2]]);
            let y = u16::from_le_bytes([record[3], record[4]]);
            let bp = CreatureBlueprint::from_compact_bytes(&record[5..LEGACY_RECORD])
                .map_err(|_| invalid)?;
            let id = if width == IMPORT_RECORD {
                u64::from_le_bytes(record[AFFLICTED_RECORD..].try_into().map_err(|_| invalid)?)
            } else {
                bp.key.individual_ordinal
            };
            let lineage = bp.genome.lineage_id.0;
            if let Some(&expected_lineage) = bank.imports.get(&id) {
                if expected_lineage != lineage || validate_import(kind, &bp, seed).is_err() {
                    return Err(invalid);
                }
            } else if bp.key.world_seed != seed
                || bp.key.individual_ordinal != id
                || bank.imports.values().any(|&seen| seen == lineage)
            {
                return Err(invalid);
            }
            let count = occupancy.entry((x, y)).or_insert(0usize);
            if x >= side
                || y >= side
                || id <= prev
                || id >= next
                || bp.key.species_ordinal != kind as u32
                || bp.to_compact_bytes() != record[5..LEGACY_RECORD]
                || *count >= MAX_TILE_WILDLIFE
            {
                return Err(invalid);
            }
            let age = starting_age(bp.stage);
            let (age_ticks, energy, health) = if width >= RECORD {
                let at = LEGACY_RECORD;
                (
                    u16::from_le_bytes([record[at], record[at + 1]]),
                    u16::from_le_bytes([record[at + 2], record[at + 3]]),
                    record[at + 4],
                )
            } else {
                (age, 640, MAX_HEALTH)
            };
            if energy > MAX_ENERGY || health == 0 || health > MAX_HEALTH {
                return Err(invalid);
            }
            let affliction = if width >= AFFLICTED_RECORD {
                decode_affliction(&record[RECORD..AFFLICTED_RECORD], kind, &bp)?
            } else {
                None
            };
            let expressed = express_kind(kind, bp).map_err(|_| invalid)?;
            bank.entries.insert(
                id,
                Individual {
                    id,
                    kind,
                    x,
                    y,
                    expressed,
                    age_ticks,
                    energy,
                    health,
                    affliction,
                },
            );
            *count += 1;
            prev = id;
        }
        if width == AFFLICTED_RECORD && !bank.entries.values().any(|i| i.affliction.is_some()) {
            return Err(invalid);
        }
        let retired_imports = bank
            .imports
            .keys()
            .filter(|id| !bank.entries.contains_key(id))
            .count();
        if retired_imports as u64 > bank.losses.iter().map(|&n| u64::from(n)).sum::<u64>() {
            return Err(invalid);
        }
        bank.next_id = next;
        if forged {
            bank.sites = Some(occupancy);
        }
        Ok(bank)
    }
}

fn install_affliction(
    c: &mut Individual,
    effect: AfflictionEffect,
    remaining_ticks: u8,
    echo_pending: bool,
) -> Result<(), BestiaryError> {
    if !effect.eligible(c.kind) {
        return Err(BestiaryError::Immune);
    }
    let existing = c
        .expressed
        .blueprint
        .affliction
        .as_ref()
        .map_or(0, AfflictionProfile::code);
    let base_profile = c.affliction.map_or(existing, |a| a.base_profile);
    let mut bp = c.expressed.blueprint.clone();
    bp.affliction = effect.profile();
    c.expressed = express_kind(c.kind, bp)?;
    c.affliction = Some(AfflictionStatus {
        effect,
        remaining_ticks,
        base_profile,
        echo_pending,
    });
    Ok(())
}

fn clear_affliction(c: &mut Individual) -> Result<(), BestiaryError> {
    let Some(status) = c.affliction else {
        return Ok(());
    };
    let mut bp = c.expressed.blueprint.clone();
    bp.affliction =
        AfflictionProfile::from_code(status.base_profile).ok_or(BestiaryError::InvalidGenome)?;
    c.expressed = express_kind(c.kind, bp)?;
    c.affliction = None;
    Ok(())
}

fn decode_affliction(
    bytes: &[u8],
    kind: Kind,
    bp: &CreatureBlueprint,
) -> Result<Option<AfflictionStatus>, BestiaryError> {
    let invalid = BestiaryError::InvalidSnapshot;
    if bytes == [0; 4] {
        return Ok(None);
    }
    let effect =
        AfflictionEffect::from_byte(bytes[0].checked_sub(1).ok_or(invalid)?).ok_or(invalid)?;
    let remaining_ticks = bytes[1];
    let base_profile = bytes[2];
    let echo_pending = match bytes[3] {
        0 => false,
        1 => true,
        _ => return Err(invalid),
    };
    if effect == AfflictionEffect::Clear
        || remaining_ticks == 0
        || remaining_ticks > effect.direct_duration()
        || !effect.eligible(kind)
        || (echo_pending && (effect != AfflictionEffect::PrismBind || remaining_ticks < 24))
        || AfflictionProfile::from_code(base_profile).is_none()
        || bp.affliction != effect.profile()
    {
        return Err(invalid);
    }
    Ok(Some(AfflictionStatus {
        effect,
        remaining_ticks,
        base_profile,
        echo_pending,
    }))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DeathCause {
    Age,
    Hazard,
    Starvation,
    Predation { id: u64 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Death {
    pub id: u64,
    pub kind: Kind,
    pub cause: DeathCause,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct StepReport {
    pub births: Vec<u64>,
    pub moved: u32,
    pub habitat_fed: u32,
    pub hunted: u32,
    pub ward_blocks: u32,
    pub affliction_contacts: Vec<AfflictionContact>,
    pub deaths: Vec<Death>,
    pub extinctions: Vec<Kind>,
}

fn neighbors((x, y): Tile, side: u16) -> [Option<Tile>; 4] {
    [
        x.checked_sub(1).map(|i| (i, y)),
        x.checked_add(1).filter(|&i| i < side).map(|i| (i, y)),
        y.checked_sub(1).map(|i| (x, i)),
        y.checked_add(1).filter(|&i| i < side).map(|i| (x, i)),
    ]
}

fn starting_age(stage: DevelopmentalStage) -> u16 {
    match stage {
        DevelopmentalStage::Dormant | DevelopmentalStage::Hatchling => 0,
        DevelopmentalStage::Juvenile => 32,
        DevelopmentalStage::YoungAdult => 64,
        DevelopmentalStage::MatureAdult
        | DevelopmentalStage::Elder
        | DevelopmentalStage::AncientExtraordinary => 96,
    }
}

fn lifespan(c: &Individual) -> u16 {
    lineage_lifespan(c.expressed.blueprint.genome.lineage_id.0)
}

fn lineage_lifespan(lineage: u64) -> u16 {
    600 + (lineage % 300) as u16
}

fn validate_import(kind: Kind, bp: &CreatureBlueprint, seed: u64) -> Result<(), BestiaryError> {
    let (kingdom, plan, _) = kind.template();
    if bp.key.world_seed == seed {
        return Err(BestiaryError::DuplicateImport);
    }
    if bp.key.species_ordinal != kind as u32
        || bp.key.individual_ordinal == 0
        || bp.kingdom != kingdom
        || bp.plan != plan
        || !matches!(
            bp.stage,
            DevelopmentalStage::Hatchling
                | DevelopmentalStage::Juvenile
                | DevelopmentalStage::YoungAdult
                | DevelopmentalStage::MatureAdult
                | DevelopmentalStage::Elder
        )
    {
        return Err(BestiaryError::UnsupportedTaxon);
    }
    Ok(())
}

fn age_stage(age: u16, max: u16) -> DevelopmentalStage {
    use DevelopmentalStage::*;
    if age < 32 {
        Hatchling
    } else if age < 64 {
        Juvenile
    } else if age < 96 {
        YoungAdult
    } else if age >= max.saturating_sub(120) {
        Elder
    } else {
        MatureAdult
    }
}

fn traversable(kind: Kind, cell: EntropyCell) -> bool {
    if !cell.material.is_solid()
        || cell.burning
        || cell.lava_mu > 0
        || !(-650..=700).contains(&cell.temp_d10)
    {
        return false;
    }
    match kind {
        Kind::AbyssShoal => cell.water_mu >= 180 && cell.ice_mu < 100,
        Kind::AetherDrift => cell.water_mu <= 220,
        _ => cell.water_mu <= 80,
    }
}

fn thermal_quality(c: &Individual, cell: EntropyCell) -> i32 {
    let optimum = (c.expressed.thermal_optimum_c * 10.0).round() as i32;
    (230 - (i32::from(cell.temp_d10) - optimum).abs()).max(0) / 4
}

fn habitat_credit(c: &Individual, cell: EntropyCell, tick: u64) -> u16 {
    match c.expressed.diet {
        DietKind::Herbivore
            if c.kind == Kind::AbyssShoal && cell.water_mu >= 180 && cell.ice_mu < 100 =>
        {
            if cell.soil_moisture_mu >= 300 || cell.vegetation_mu > 0 {
                50
            } else {
                0
            }
        }
        DietKind::Herbivore if cell.vegetation_mu >= 100 => 45,
        DietKind::MycoCultivator
            if cell.soil_moisture_mu >= 350
                && matches!(
                    cell.material,
                    EntropyMaterial::Soil | EntropyMaterial::Timber
                ) =>
        {
            48
        }
        DietKind::Lithovore if cell.material.is_foundation() && cell.durability >= 300 => 46,
        DietKind::SolarResonator if tick % 96 < 56 && cell.water_mu <= 180 => 70,
        _ => 0,
    }
}

fn express_kind(kind: Kind, bp: CreatureBlueprint) -> Result<ExpressedOrganism, BestiaryError> {
    let (kingdom, plan, diet) = kind.template();
    if bp.kingdom != kingdom || bp.plan != plan {
        return Err(BestiaryError::InvalidGenome);
    }
    let expressed = ExpressedOrganism::from_blueprint(bp);
    if !expressed.is_valid
        || expressed.diet != diet
        || expressed.locomotion != plan.primary_locomotion()
    {
        return Err(BestiaryError::InvalidGenome);
    }
    Ok(expressed)
}

/// Scope of this app's planar procedural specimen recipes. A profile is a
/// checked generation contract, NOT a simulated cave volume or spawned actor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BiomeProfile {
    TemperateCanopy,
    DampForestFloor,
    MineralShelf,
    OpenWater,
    SunlitHighland,
    CooledVolcanic,
    UmbralFloor,
}

impl BiomeProfile {
    pub const fn label(self) -> &'static str {
        match self {
            Self::TemperateCanopy => "Temperate Canopy",
            Self::DampForestFloor => "Damp Forest Floor",
            Self::MineralShelf => "Mineral Shelf",
            Self::OpenWater => "Open Water",
            Self::SunlitHighland => "Sunlit Highland",
            Self::CooledVolcanic => "Cooled Volcanic Shelf",
            Self::UmbralFloor => "Umbral Floor",
        }
    }

    pub fn admits(self, cell: EntropyCell) -> bool {
        if !cell.material.is_solid()
            || cell.burning
            || cell.lava_mu != 0
            || !(-500..=550).contains(&cell.temp_d10)
        {
            return false;
        }
        let rich = matches!(
            cell.material,
            EntropyMaterial::Soil | EntropyMaterial::Timber
        );
        let rock = cell.material.is_foundation() || cell.material == EntropyMaterial::Rubble;
        let dry = cell.water_mu <= 80;
        match self {
            Self::TemperateCanopy => {
                dry && rich && cell.vegetation_mu >= 180 && (80..=340).contains(&cell.temp_d10)
            }
            Self::DampForestFloor => dry && rich && cell.soil_moisture_mu >= 550,
            Self::MineralShelf => dry && rock,
            Self::OpenWater => cell.water_mu >= 200 && cell.ice_mu < 100,
            Self::SunlitHighland => dry && cell.elevation_cm >= 900,
            Self::CooledVolcanic => dry && rock && cell.temp_d10 >= 320,
            Self::UmbralFloor => dry && (rich || rock) && cell.influence_fields[3] >= 200,
        }
    }

    fn supports(self, kingdom: KingdomId, plan: BodyPlan) -> bool {
        use BiomeProfile::*;
        use BodyPlan::*;
        use KingdomId::*;
        // Deliberately omit maps that the planar app cannot qualify (e.g.
        // subterranean body plans needing tunnel volumes or giant collisions).
        kingdom.preferred_plans().contains(&plan)
            && matches!(
                (self, kingdom, plan),
                (
                    TemperateCanopy,
                    VerdantWoodlands,
                    CervidQuadruped
                        | BotanicalAmbulatory
                        | AvianWinged
                        | HexapodArthropod
                        | ArmoredCarapace
                ) | (
                    DampForestFloor,
                    BioluminescentFungal,
                    MyceloidBiped
                        | HexapodArthropod
                        | BotanicalAmbulatory
                        | GelatinousAmoeboid
                        | AerostatMedusa
                ) | (
                    DampForestFloor,
                    MicrofaunaTinyLife,
                    HexapodArthropod | OctopodArachnid | GelatinousAmoeboid | MyceloidBiped
                ) | (
                    MineralShelf,
                    CrystallineCaverns,
                    CrystallineConstruct | OctopodArachnid | SerpentineSegmented | ArmoredCarapace
                ) | (OpenWater, OceanicAbyssal, AquaticPelagic | AerostatMedusa)
                    | (
                        SunlitHighland,
                        CelestialFloating,
                        AerostatMedusa | AvianWinged | AstralXenomorph
                    )
                    | (
                        CooledVolcanic,
                        VolcanicExtreme,
                        ArmoredCarapace
                            | SerpentineSegmented
                            | HexapodArthropod
                            | CrystallineConstruct
                    )
                    | (
                        UmbralFloor,
                        CorruptedAfflicted,
                        AstralXenomorph
                            | BotanicalAmbulatory
                            | OctopodArachnid
                            | MyceloidBiped
                            | GelatinousAmoeboid
                    )
                    | (
                        UmbralFloor,
                        XenomorphicUnknown,
                        AstralXenomorph
                            | CrystallineConstruct
                            | AerostatMedusa
                            | GelatinousAmoeboid
                    )
            )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProceduralSpecimen {
    pub profile: BiomeProfile,
    pub organism: ExpressedOrganism,
}

/// Generate a portable ETHELIA recipe for an explicit kingdom/body plan,
/// using app terrain only as an input. No live population, UI kind,
/// bestiary slot, or record discriminator is allocated by this function.
pub fn generate_procedural_specimen(
    seed: u64,
    [x, y]: [u16; 2],
    ordinal: u32,
    profile: BiomeProfile,
    kingdom: KingdomId,
    plan: BodyPlan,
    cell: EntropyCell,
) -> Result<ProceduralSpecimen, BestiaryError> {
    if !profile.supports(kingdom, plan) {
        return Err(BestiaryError::UnsupportedTaxon);
    }
    if !profile.admits(cell) {
        return Err(BestiaryError::Unsuitable);
    }
    let key = EtheliaSeedKey::for_species(
        seed,
        i32::from(x / 16),
        i32::from(y / 16),
        0x8000_0000 | (u32::from(kingdom as u8) << 4) | u32::from(plan as u8),
    )
    .for_individual(u64::from(ordinal) + 1);
    let env = RegionalEnvironment {
        temp_c: f32::from(cell.temp_d10) * 0.1,
        moisture: (f32::from(cell.soil_moisture_mu) / 1000.0).clamp(0.0, 1.0),
        light_level: match profile {
            BiomeProfile::SunlitHighland => 0.92,
            BiomeProfile::OpenWater => 0.34,
            BiomeProfile::DampForestFloor | BiomeProfile::UmbralFloor => 0.27,
            _ => 0.70,
        },
        crystal_density: if matches!(
            profile,
            BiomeProfile::MineralShelf | BiomeProfile::CooledVolcanic
        ) {
            0.72
        } else {
            0.05
        },
        gravity_g: 1.0,
    };
    let blueprint = CreatureBlueprint::generate(
        key,
        kingdom,
        plan,
        DevelopmentalStage::MatureAdult,
        env,
        DiscoveryTuning::default(),
        None,
    );
    // Strict ETH1 round trip catches noncanonical recipes, not just morphology.
    let card = TraitCard::from_blueprint(&blueprint).map_err(|_| BestiaryError::InvalidGenome)?;
    let organism = card.express();
    if (organism.blueprint.kingdom, organism.blueprint.plan) != (kingdom, plan)
        || organism.locomotion != plan.primary_locomotion()
        || !organism.is_valid
    {
        return Err(BestiaryError::InvalidGenome);
    }
    Ok(ProceduralSpecimen { profile, organism })
}

// This lab is a reproducible, opt-in engine demonstration. Its aggregate
// counts, artificial initial condition and donor budget are not live tiles.
pub const MAX_REFERENCE_TICKS: u64 = 16_000;
pub const MAX_REFERENCE_EVENTS: usize = 96;
const REFERENCE_DONOR_MAX: u16 = 96;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LabDonor {
    pub region: (i32, i32),
    /// Pollinator, herbivore, myco, lithovore, scavenger, predator.
    pub stock: [u16; 6],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EcologyOperation {
    Lod(SimLodLevel),
    Regime(EcosystemRegime),
    Recolonize { diet: DietKind, units: u16 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EcologyEvent {
    pub tick: u64,
    pub operation: EcologyOperation,
}

/// A replay contract, not a dump of ETHELIA's incomplete scalar digest.
/// Persist initial seed/regime/donor, current tick, then ordered commands.
#[derive(Clone, Debug, PartialEq)]
pub struct EcologyReplay {
    pub seed: u64,
    pub initial_regime: EcosystemRegime,
    pub initial_donor: LabDonor,
    pub tick: u64,
    pub events: Vec<EcologyEvent>,
}

pub struct ReferenceEcology {
    model: EtheliaEcosystemWorld,
    donor: LabDonor,
    replay: EcologyReplay,
}

impl ReferenceEcology {
    pub fn new(seed: u64, regime: EcosystemRegime, donor: LabDonor) -> Result<Self, BestiaryError> {
        if !valid_regime(regime)
            || donor.stock.into_iter().map(u32::from).sum::<u32>() > u32::from(REFERENCE_DONOR_MAX)
        {
            return Err(BestiaryError::LabLimit);
        }
        Ok(Self {
            model: EtheliaEcosystemWorld::with_config(seed, AegisProfile::Balanced, regime, false),
            donor,
            replay: EcologyReplay {
                seed,
                initial_regime: regime,
                initial_donor: donor,
                tick: 0,
                events: Vec::new(),
            },
        })
    }

    pub fn model(&self) -> &EtheliaEcosystemWorld {
        &self.model
    }
    pub fn donor(&self) -> LabDonor {
        self.donor
    }
    pub fn replay(&self) -> &EcologyReplay {
        &self.replay
    }

    pub fn step(&mut self) -> Result<(), BestiaryError> {
        if self.model.tick >= MAX_REFERENCE_TICKS {
            return Err(BestiaryError::LabLimit);
        }
        self.model.step_tick();
        self.replay.tick = self.model.tick;
        Ok(())
    }

    /// A unit of declared donor reserve is debited for each accepted migrant.
    /// No reference action spawns, despawns or overwrites a world Individual.
    pub fn apply(&mut self, operation: EcologyOperation) -> Result<(), BestiaryError> {
        if self.replay.events.len() >= MAX_REFERENCE_EVENTS {
            return Err(BestiaryError::LabLimit);
        }
        match operation {
            EcologyOperation::Lod(lod) => self.model.transition_lod(lod),
            EcologyOperation::Regime(regime) if valid_regime(regime) => self.model.regime = regime,
            EcologyOperation::Regime(_) => return Err(BestiaryError::LabLimit),
            EcologyOperation::Recolonize { diet, units } => {
                let g = guild_index(diet).ok_or(BestiaryError::InvalidMigration)?;
                let (current, cap) = guild_capacity(&self.model, g);
                // ETHELIA clamps aggregate populations independently of actor
                // counts. Refuse rather than let arrivals exceed aggregate room.
                if units == 0
                    || units > 50
                    || units > self.donor.stock[g]
                    || f32::from(units) > cap - current
                {
                    return Err(BestiaryError::InvalidMigration);
                }
                let n = self
                    .model
                    .recolonize_from_neighbor(diet, f32::from(units), self.donor.region)
                    .map_err(|_| BestiaryError::InvalidMigration)?;
                debug_assert_eq!(n, u32::from(units)); // exact integer input
                self.donor.stock[g] -= units;
            }
        }
        self.replay.events.push(EcologyEvent {
            tick: self.model.tick,
            operation,
        });
        Ok(())
    }

    pub fn restore(record: &EcologyReplay) -> Result<Self, BestiaryError> {
        if record.tick > MAX_REFERENCE_TICKS || record.events.len() > MAX_REFERENCE_EVENTS {
            return Err(BestiaryError::InvalidSnapshot);
        }
        let mut lab = Self::new(record.seed, record.initial_regime, record.initial_donor)?;
        for event in &record.events {
            if event.tick < lab.model.tick || event.tick > record.tick {
                return Err(BestiaryError::InvalidSnapshot);
            }
            while lab.model.tick < event.tick {
                lab.step()?;
            }
            lab.apply(event.operation)?;
        }
        while lab.model.tick < record.tick {
            lab.step()?;
        }
        Ok(lab)
    }
}

fn guild_index(diet: DietKind) -> Option<usize> {
    Some(match diet {
        DietKind::Pollinator => 0,
        DietKind::Herbivore => 1,
        DietKind::MycoCultivator => 2,
        DietKind::Lithovore => 3,
        DietKind::Scavenger => 4,
        DietKind::Predator => 5,
        _ => return None,
    })
}

fn guild_capacity(m: &EtheliaEcosystemWorld, g: usize) -> (f32, f32) {
    [
        (m.pollinator_pop, 65.0),
        (m.herbivore_pop, 65.0),
        (m.myco_pop, 52.0),
        (m.lithovore_pop, 40.0),
        (m.scavenger_pop, 42.0),
        (m.predator_pop, 24.0),
    ][g]
}

fn valid_regime(regime: EcosystemRegime) -> bool {
    match regime {
        EcosystemRegime::SevereDrought {
            start_tick,
            end_tick,
            flora_factor,
        } => {
            start_tick < end_tick
                && end_tick <= MAX_REFERENCE_TICKS
                && (0.0..=1.0).contains(&flora_factor)
        }
        EcosystemRegime::CatastrophicCollapse { start_tick } => start_tick <= MAX_REFERENCE_TICKS,
        EcosystemRegime::Normal => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn land() -> EntropyCell {
        EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 420,
            soil_moisture_mu: 700,
            ..EntropyCell::default()
        }
    }

    #[test]
    fn stock_square_bestiary_far_corner_is_not_truncated_in_abg() {
        let mut a = Bestiary::new(501, 256);
        let tile = EntropyCell {
            material: EntropyMaterial::Soil,
            vegetation_mu: 420,
            soil_moisture_mu: 700,
            temp_d10: 200,
            ..Default::default()
        };
        let ground = |x, y| ((254..=255).contains(&x) && (254..=255).contains(&y)).then_some(tile);
        assert!(a.spawn(Kind::VerdantStag, 256, 255, tile).is_err());
        let id = a.spawn(Kind::VerdantStag, 255, 255, tile).unwrap();
        let saved = a.encode();
        assert!(Bestiary::decode(&saved, 501, 128).is_err());
        for side in [129, 255, 257] {
            assert!(Bestiary::decode(&Bestiary::new(501, side).encode(), 501, side).is_err());
        }
        let mut b = Bestiary::decode(&saved, 501, 256).unwrap();
        assert_eq!((b.get(id).unwrap().x, b.get(id).unwrap().y), (255, 255));
        for tick in 1..=4 {
            a.step(tick, ground);
            b.step(tick, ground);
            assert_eq!(a.encode(), b.encode());
        }
        let actor = b.get(id).unwrap();
        assert!((254..=255).contains(&actor.x) && (254..=255).contains(&actor.y));
    }

    #[test]
    fn actual_kingdom_plan_genetics_and_canonical_identity() {
        let mut a = Bestiary::new(502, 32);
        let mut b = Bestiary::new(502, 32);
        for bank in [&mut a, &mut b] {
            for (n, kind) in Kind::ALL.into_iter().enumerate() {
                let (kingdom, plan, diet) = kind.template();
                let cell = match kind {
                    Kind::CrystalGrazer => EntropyCell {
                        material: EntropyMaterial::Stone,
                        ..land()
                    },
                    Kind::AbyssShoal => EntropyCell {
                        water_mu: 800,
                        ..land()
                    },
                    _ => land(),
                };
                let id = bank.spawn(kind, (n + 1) as u16, 5, cell).unwrap();
                let org = bank.get(id).unwrap().organism();
                assert_eq!(
                    (org.blueprint.kingdom, org.blueprint.plan, org.diet),
                    (kingdom, plan, diet)
                );
                assert_eq!(org.locomotion, plan.primary_locomotion());
            }
            let p = bank.spawn(Kind::VerdantStag, 2, 5, land()).unwrap();
            let child = bank.breed(1, p, 1, 5, land()).unwrap();
            let c = &bank.get(child).unwrap().organism().blueprint;
            assert_eq!(
                c.genome.parent_a,
                Some(bank.get(1).unwrap().organism().blueprint.genome.lineage_id)
            );
            assert_eq!(
                c.genome.parent_b,
                Some(bank.get(p).unwrap().organism().blueprint.genome.lineage_id)
            );
            assert_eq!(c.genome.generation, 1);
            assert_eq!(c.stage, DevelopmentalStage::Hatchling);
        }
        assert_eq!(a.encode(), b.encode());
        assert_eq!(Bestiary::decode(&a.encode(), 502, 32).unwrap(), a);
        let mut damaged = a.encode();
        let i = damaged.len() - 6;
        damaged[i] ^= 1;
        assert_eq!(
            Bestiary::decode(&damaged, 502, 32),
            Err(BestiaryError::InvalidSnapshot)
        );
        let backup = a.encode();
        assert_eq!(
            a.spawn(Kind::AbyssShoal, 9, 9, land()),
            Err(BestiaryError::Unsuitable)
        );
        assert_eq!(
            a.breed(1, 2, 1, 5, land()),
            Err(BestiaryError::IncompatibleParents)
        );
        assert_eq!(a.encode(), backup);
    }

    #[test]
    fn world_wildlife_moves_only_where_safe_and_replays_live_vitals() {
        let mut life = Bestiary::new(612, 32);
        let stag = life.spawn(Kind::VerdantStag, 6, 6, land()).unwrap();
        let fish = life
            .spawn(
                Kind::AbyssShoal,
                8,
                8,
                EntropyCell {
                    water_mu: 500,
                    ..land()
                },
            )
            .unwrap();
        let terrain = |x: u16, y: u16| {
            if y == 8 && (7..=12).contains(&x) {
                Some(EntropyCell {
                    water_mu: 500,
                    ..land()
                })
            } else if x == 7 && y != 8 {
                Some(EntropyCell {
                    lava_mu: 900,
                    ..land()
                })
            } else {
                Some(land())
            }
        };
        let mut moves = 0;
        for tick in 1..=15 {
            moves += life.step(tick, terrain).moved;
        }
        assert!(moves > 0);
        assert_eq!(life.get(fish).unwrap().y, 8);
        assert!(life.get(stag).unwrap().x < 7);
        assert_eq!(life.get(stag).unwrap().age_ticks, 111);
        let mut reopened = Bestiary::decode(&life.encode(), 612, 32).unwrap();
        for tick in 16..=32 {
            assert_eq!(life.step(tick, terrain), reopened.step(tick, terrain));
            assert_eq!(life.encode(), reopened.encode());
        }
        let before = life.encode();
        assert_eq!(life.step(32, terrain), StepReport::default());
        assert_eq!(life.encode(), before);
    }

    #[test]
    fn actual_predation_and_local_extinction_respect_the_water_barrier() {
        fn trial(blocked: bool) -> (u32, bool, u32, Bestiary) {
            let mut life = Bestiary::new(615, 32);
            let hunter = life.spawn(Kind::GloomStalker, 5, 5, land()).unwrap();
            let prey = life.spawn(Kind::VerdantStag, 7, 5, land()).unwrap();
            let terrain = |x: u16, y: u16| {
                if y != 5 || !(5..=7).contains(&x) {
                    return None;
                }
                let water_mu = if x == 6 && blocked { 600 } else { 0 };
                Some(EntropyCell { water_mu, ..land() })
            };
            let mut hunted = 0;
            for tick in 1..=18 {
                hunted += life.step(tick, terrain).hunted;
            }
            assert!(life.get(hunter).is_some());
            (
                hunted,
                life.get(prey).is_some(),
                life.losses(Kind::VerdantStag),
                life,
            )
        }
        let (kills, alive, losses, mut opened) = trial(false);
        assert_eq!((kills, alive, losses), (1, false, 1));
        let (kills, alive, losses, _) = trial(true);
        assert_eq!((kills, alive, losses), (0, true, 0));
        let before = opened.individuals().len();
        for tick in 19..=25 {
            opened.step(tick, |_, _| Some(land()));
        }
        assert_eq!(opened.individuals().len(), before);
        assert_eq!(opened.losses(Kind::VerdantStag), 1);
    }

    #[test]
    fn stranded_shoal_reports_one_extinction_and_rewatering_does_not_resurrect() {
        let mut life = Bestiary::new(33, 32);
        let shoal = life
            .spawn(
                Kind::AbyssShoal,
                9,
                9,
                EntropyCell {
                    water_mu: 600,
                    ..land()
                },
            )
            .unwrap();
        let mut lost = Vec::new();
        let mut extinct = Vec::new();
        for tick in 1..=20 {
            let state = life.step(tick, |_, _| Some(land()));
            lost.extend(state.deaths);
            extinct.extend(state.extinctions);
        }
        assert_eq!(
            lost,
            vec![Death {
                id: shoal,
                kind: Kind::AbyssShoal,
                cause: DeathCause::Hazard
            }]
        );
        assert_eq!(extinct, vec![Kind::AbyssShoal]);
        let mut loaded = Bestiary::decode(&life.encode(), 33, 32).unwrap();
        assert_eq!(
            loaded.step(21, |_, _| Some(EntropyCell {
                water_mu: 600,
                ..land()
            })),
            StepReport::default()
        );
        assert_eq!(loaded.individuals().len(), 0);
        assert_eq!(loaded.losses(Kind::AbyssShoal), 1);
    }

    #[test]
    fn legacy_identity_migrates_without_synthetic_births_or_age() {
        let mut life = Bestiary::new(501, 32);
        let id = life.spawn(Kind::LanternMycelith, 5, 5, land()).unwrap();
        let current = life.encode();
        let mut old = current[..LEGACY_HEADER].to_vec();
        old[..4].copy_from_slice(b"ABG1");
        old.extend_from_slice(&current[HEADER..HEADER + LEGACY_RECORD]);
        let restored = Bestiary::decode(&old, 501, 32).unwrap();
        assert_eq!(restored.encode(), current);
        assert_eq!(restored.individuals().len(), 1);
        assert_eq!(restored.get(id).unwrap().age_ticks, 96);
    }

    #[test]
    fn live_trait_edit_reexpresses_without_changing_lineage_or_vitals() {
        let mut life = Bestiary::new(123, 32);
        let a = life.spawn(Kind::VerdantStag, 5, 5, land()).unwrap();
        let b = life.spawn(Kind::VerdantStag, 6, 5, land()).unwrap();
        let child = life.breed(a, b, 5, 5, land()).unwrap();
        for tick in 1..=8 {
            life.step(tick, |_, _| Some(land()));
        }
        let same = life.get(child).unwrap().clone();
        let semantics = |i: &Individual| {
            let g = &i.organism().blueprint.genome;
            (
                i.id,
                i.kind,
                i.x,
                i.y,
                i.age_ticks,
                i.health,
                i.energy,
                g.lineage_id,
                g.parent_a,
                g.parent_b,
                g.generation,
            )
        };
        life.edit_trait(child, 0, 1000).unwrap();
        life.edit_trait(child, 1, 1000).unwrap();
        life.edit_trait(child, 2, 1000).unwrap();
        let edited = life.get(child).unwrap();
        assert_eq!(semantics(edited), semantics(&same));
        assert_ne!(edited.organism().body_scale, same.organism().body_scale);
        assert_ne!(
            edited.organism().stride_freq_hz,
            same.organism().stride_freq_hz
        );
        assert_eq!(edited.organism().iridescence, 1.0);
        assert!(edited.organism().bioluminescence > same.organism().bioluminescence);
        let bytes = life.encode();
        assert_eq!(Bestiary::decode(&bytes, 123, 32).unwrap(), life);
        assert_eq!(
            life.edit_trait(child, 8, 50),
            Err(BestiaryError::InvalidTrait)
        );
        assert_eq!(
            life.edit_trait(child, 0, 1001),
            Err(BestiaryError::InvalidTrait)
        );
        assert_eq!(
            life.edit_trait(99, 0, 500),
            Err(BestiaryError::MissingIndividual)
        );
        assert_eq!(life.encode(), bytes);
    }

    #[test]
    fn procedural_profiles_generate_actual_extra_taxa_without_relabeling_live_kinds() {
        use BiomeProfile::*;
        use BodyPlan::*;
        use KingdomId::*;
        let fixture = [
            (TemperateCanopy, VerdantWoodlands, AvianWinged, land()),
            (
                DampForestFloor,
                BioluminescentFungal,
                GelatinousAmoeboid,
                land(),
            ),
            (
                DampForestFloor,
                MicrofaunaTinyLife,
                HexapodArthropod,
                land(),
            ),
            (
                CooledVolcanic,
                VolcanicExtreme,
                ArmoredCarapace,
                EntropyCell {
                    material: EntropyMaterial::Stone,
                    temp_d10: 385,
                    ..land()
                },
            ),
            (
                UmbralFloor,
                XenomorphicUnknown,
                AstralXenomorph,
                EntropyCell {
                    influence_fields: [0, 0, 0, 400],
                    ..land()
                },
            ),
        ];
        let life = Bestiary::new(414, 32);
        let bytes = life.encode();
        for (profile, kingdom, body, cell) in fixture {
            let make =
                || generate_procedural_specimen(414, [8, 8], 0, profile, kingdom, body, cell);
            let specimen = make().unwrap();
            assert_eq!(make().unwrap(), specimen);
            let org = specimen.organism;
            assert_eq!((org.blueprint.kingdom, org.blueprint.plan), (kingdom, body));
            assert_eq!(org.locomotion, body.primary_locomotion());
            assert!(Kind::ALL.into_iter().all(|k| {
                let (a, b, _) = k.template();
                (a, b) != (kingdom, body)
            }));
            let portable = TraitCard::from_blueprint(&org.blueprint).unwrap();
            assert_eq!(portable.express(), org);
        }
        assert_eq!(
            generate_procedural_specimen(
                414,
                [8, 8],
                0,
                OpenWater,
                OceanicAbyssal,
                AquaticPelagic,
                land()
            ),
            Err(BestiaryError::Unsuitable)
        );
        assert_eq!(
            generate_procedural_specimen(
                414,
                [8, 8],
                0,
                MineralShelf,
                SubterraneanCivilizations,
                BurrowingVermiform,
                land()
            ),
            Err(BestiaryError::UnsupportedTaxon)
        );
        assert_eq!(
            generate_procedural_specimen(
                414,
                [8, 8],
                0,
                TemperateCanopy,
                OceanicAbyssal,
                AvianWinged,
                land()
            ),
            Err(BestiaryError::UnsupportedTaxon)
        );
        assert_eq!(life.encode(), bytes);
    }

    #[test]
    fn magical_overlay_reexpresses_retains_vitals_and_replays_expiry() {
        let mut afflicted = Bestiary::new(927, 32);
        let id = afflicted.spawn(Kind::VerdantStag, 8, 8, land()).unwrap();
        let before = afflicted.get(id).unwrap().clone();
        let mut control = afflicted.clone();
        afflicted
            .cast_affliction(id, AfflictionEffect::PrismBind)
            .unwrap();
        let bound = afflicted.get(id).unwrap();
        assert_eq!(bound.affliction().unwrap().remaining_ticks, 32);
        assert_eq!(
            bound.organism().blueprint.affliction,
            AfflictionEffect::PrismBind.profile()
        );
        assert_eq!(
            (bound.id, bound.age_ticks, bound.health, bound.energy),
            (before.id, before.age_ticks, before.health, before.energy)
        );
        let mut stable_ground = land();
        stable_ground.vegetation_mu = 0;
        for tick in 1..=4 {
            afflicted.step(tick, |_, _| Some(stable_ground));
            control.step(tick, |_, _| Some(stable_ground));
        }
        assert_eq!(
            control.get(id).unwrap().energy - afflicted.get(id).unwrap().energy,
            32
        );
        let mut cold = Bestiary::decode(&afflicted.encode(), 927, 32).unwrap();
        assert!(afflicted.encode().starts_with(b"ABG3"));
        for tick in 5..=32 {
            assert_eq!(
                afflicted.step(tick, |_, _| Some(stable_ground)),
                cold.step(tick, |_, _| Some(stable_ground))
            );
            assert_eq!(afflicted.encode(), cold.encode());
        }
        let after = afflicted.get(id).unwrap();
        assert!(after.affliction().is_none());
        assert_eq!(after.organism().blueprint, before.organism().blueprint);
        assert!(afflicted.encode().starts_with(b"ABG2"));

        afflicted
            .cast_affliction(id, AfflictionEffect::LanternSurge)
            .unwrap();
        assert_eq!(
            afflicted.get(id).unwrap().organism().blueprint.affliction,
            AfflictionEffect::LanternSurge.profile()
        );
        afflicted
            .cast_affliction(id, AfflictionEffect::Clear)
            .unwrap();
        assert_eq!(
            afflicted.get(id).unwrap().organism().blueprint,
            before.organism().blueprint
        );
    }

    #[test]
    fn prism_echo_is_once_cardinal_and_cannot_cross_unsafe_ground_or_affect_crystal() {
        let trial = |dist: u16, water: u32, immune: bool| {
            let mut life = Bestiary::new(499, 32);
            let source = life.spawn(Kind::LanternMycelith, 5, 5, land()).unwrap();
            let rock = EntropyCell {
                material: EntropyMaterial::Stone,
                ..land()
            };
            let target = if immune {
                life.spawn(Kind::CrystalGrazer, 5 + dist, 5, rock).unwrap()
            } else {
                life.spawn(Kind::VerdantStag, 5 + dist, 5, land()).unwrap()
            };
            for x in [5, 5 + dist] {
                for _ in 0..2 {
                    life.spawn(Kind::CrystalGrazer, x, 5, rock).unwrap();
                }
            }
            if immune {
                let before = life.encode();
                assert_eq!(
                    life.cast_affliction(target, AfflictionEffect::PrismBind),
                    Err(BestiaryError::Immune)
                );
                assert_eq!(life.encode(), before);
            }
            life.cast_affliction(source, AfflictionEffect::PrismBind)
                .unwrap();
            // Advance eight safe ticks; both tiles are at the real occupancy limit.
            let safe = |x, y| (y == 5 && (x == 5 || x == 5 + dist)).then_some(land());
            for tick in 1..=8 {
                assert!(life.step(tick, safe).affliction_contacts.is_empty());
            }
            let echo = life.step(9, |x, y| {
                safe(x, y).map(|tile| EntropyCell {
                    water_mu: if x == 5 + dist { water } else { 0 },
                    ..tile
                })
            });
            let has_contact = echo.affliction_contacts
                == [AfflictionContact {
                    source,
                    target,
                    effect: AfflictionEffect::PrismBind,
                }];
            let affected = life.get(target).unwrap().affliction().is_some();
            for tick in 10..=32 {
                assert!(life.step(tick, safe).affliction_contacts.is_empty());
            }
            (has_contact, affected)
        };
        assert_eq!(trial(1, 0, false), (true, true));
        assert_eq!(trial(2, 0, false), (false, false));
        assert_eq!(trial(1, 600, false), (false, false));
        assert_eq!(trial(1, 0, true), (false, false));
    }

    #[test]
    fn offspring_does_not_inherit_temporary_spell_and_real_stage_changes_later() {
        let mut life = Bestiary::new(703, 32);
        let a = life.spawn(Kind::VerdantStag, 5, 5, land()).unwrap();
        let b = life.spawn(Kind::VerdantStag, 6, 5, land()).unwrap();
        let mut untreated = life.clone();
        let control = untreated.breed(a, b, 5, 5, land()).unwrap();
        life.cast_affliction(a, AfflictionEffect::PrismBind)
            .unwrap();
        let child = life.breed(a, b, 5, 5, land()).unwrap();
        let born = life.get(child).unwrap().organism().clone();
        assert_eq!(born, untreated.get(control).unwrap().organism().clone());
        assert_eq!(born.blueprint.stage, DevelopmentalStage::Hatchling);
        for tick in 1..=32 {
            life.step(tick, |_, _| Some(land()));
        }
        let grown = life.get(child).unwrap().organism();
        assert_eq!(grown.blueprint.stage, DevelopmentalStage::Juvenile);
        assert_eq!(grown.blueprint.genome, born.blueprint.genome);
        assert!(grown.body_scale > born.body_scale);
    }

    #[test]
    fn physical_recolonization_moves_one_original_donor_without_creation() {
        let mut life = Bestiary::new(813, 32);
        let fish = EntropyCell {
            water_mu: 700,
            ..land()
        };
        let id = life.spawn(Kind::AbyssShoal, 12, 12, fish).unwrap();
        life.cast_affliction(id, AfflictionEffect::LanternSurge)
            .unwrap();
        let snapshot = life.encode();
        assert_eq!(
            life.relocate(id, 14, 12, fish),
            Err(BestiaryError::InvalidMigration)
        );
        assert_eq!(
            life.relocate(id, 13, 13, fish),
            Err(BestiaryError::InvalidMigration)
        );
        assert_eq!(
            life.relocate(id, 13, 12, land()),
            Err(BestiaryError::Unsuitable)
        );
        assert_eq!(
            life.relocate(
                id,
                13,
                12,
                EntropyCell {
                    burning: true,
                    ..fish
                }
            ),
            Err(BestiaryError::Unsuitable)
        );
        assert_eq!(life.encode(), snapshot);
        let mut donor = life.get(id).unwrap().clone();
        (donor.x, donor.y) = (13, 12);
        life.relocate(id, 13, 12, fish).unwrap();
        assert_eq!(life.get(id), Some(&donor));
        assert_eq!(life.individuals().len(), 1);
        assert_eq!(life.next_id, 2);
        assert_eq!(Bestiary::decode(&life.encode(), 813, 32).unwrap(), life);
        for _ in 0..3 {
            life.spawn(Kind::AbyssShoal, 14, 12, fish).unwrap();
        }
        let before = life.encode();
        assert_eq!(
            life.relocate(id, 14, 12, fish),
            Err(BestiaryError::Occupied)
        );
        assert_eq!(life.encode(), before);
    }

    #[test]
    fn uplift_checks_actual_stage_energy_morphology_and_terrain_without_mutation() {
        let seed = 501;
        let mut life = Bestiary::new(seed, 32);
        let id = life.spawn(Kind::LanternMycelith, 5, 5, land()).unwrap();
        let org = life.get(id).unwrap().organism();
        assert!(org.intelligence_tier >= 1);
        let cell = EntropyCell {
            temp_d10: (org.thermal_optimum_c * 10.0).round() as i16,
            ..land()
        };
        assert_eq!(
            life.can_uplift(id, 5, 5, cell),
            Err(BestiaryError::UpliftNotReady)
        );
        for tick in 1..=24 {
            life.step(tick, |x, y| ((x, y) == (5, 5)).then_some(cell));
        }
        let creature = life.get(id).unwrap();
        assert_eq!(creature.age_ticks, 120);
        let before = life.encode();
        let expected = UpliftCandidate {
            id,
            kind: Kind::LanternMycelith,
            lineage_id: creature.organism().blueprint.genome.lineage_id.0,
            intelligence_tier: creature.organism().intelligence_tier,
        };
        assert_eq!(life.can_uplift(id, 5, 5, cell), Ok(expected));
        assert_eq!(
            life.can_uplift(id, 6, 5, cell),
            Err(BestiaryError::Unsuitable)
        );
        assert_eq!(
            life.can_uplift(
                id,
                5,
                5,
                EntropyCell {
                    water_mu: 400,
                    ..cell
                }
            ),
            Err(BestiaryError::Unsuitable)
        );
        assert_eq!(life.encode(), before);
        let mut cold = Bestiary::decode(&before, seed, 32).unwrap();
        assert_eq!(cold.can_uplift(id, 5, 5, cell), Ok(expected));
        cold.cast_affliction(id, AfflictionEffect::LanternSurge)
            .unwrap();
        assert_eq!(
            cold.can_uplift(id, 5, 5, cell),
            Err(BestiaryError::UpliftNotReady)
        );
        cold.cast_affliction(id, AfflictionEffect::Clear).unwrap();
        assert_eq!(cold.can_uplift(id, 5, 5, cell), Ok(expected));
        let stag = cold.spawn(Kind::VerdantStag, 5, 5, cell).unwrap();
        assert_eq!(
            cold.can_uplift(stag, 5, 5, cell),
            Err(BestiaryError::IneligibleUplift)
        );
    }

    #[test]
    fn lab_extinction_named_lod_and_bounded_recolonization_replay() {
        let mut lab = ReferenceEcology::new(
            221,
            EcosystemRegime::CatastrophicCollapse { start_tick: 1 },
            LabDonor {
                region: (-1, 0),
                stock: [0, 4, 0, 0, 0, 0],
            },
        )
        .unwrap();
        let rare = lab
            .model()
            .active_entities
            .iter()
            .find(|e| e.is_named_or_rare)
            .unwrap()
            .id;
        lab.apply(EcologyOperation::Lod(SimLodLevel::Level1RegionalEcology))
            .unwrap();
        assert!(lab.model().identity_vault.contains_key(&rare));
        lab.apply(EcologyOperation::Lod(SimLodLevel::Level2ActiveIndividuals))
            .unwrap();
        assert!(lab.model().active_entities.iter().any(|ent| ent.id == rare));
        for _ in 0..800 {
            lab.step().unwrap();
            if lab.model().herbivore_pop == 0.0 {
                break;
            }
        }
        assert_eq!(lab.model().herbivore_pop, 0.0);
        assert!(lab
            .model()
            .extinctions
            .iter()
            .any(|e| e.guild == "herbivore"));
        lab.apply(EcologyOperation::Regime(EcosystemRegime::Normal))
            .unwrap();
        for _ in 0..6 {
            lab.step().unwrap();
        }
        assert_eq!(lab.model().herbivore_pop, 0.0);
        assert_eq!(
            lab.apply(EcologyOperation::Recolonize {
                diet: DietKind::Herbivore,
                units: 5
            }),
            Err(BestiaryError::InvalidMigration)
        );
        lab.apply(EcologyOperation::Recolonize {
            diet: DietKind::Herbivore,
            units: 3,
        })
        .unwrap();
        assert_eq!(lab.model().herbivore_pop, 3.0);
        assert_eq!(lab.donor().stock[1], 1);
        assert_eq!(
            lab.model().migrations.last().unwrap().source_region,
            (-1, 0)
        );
        let restored = ReferenceEcology::restore(lab.replay()).unwrap();
        assert_eq!(restored.model().state_digest(), lab.model().state_digest());
        assert_eq!(
            restored.model().active_entities,
            lab.model().active_entities
        );
        assert_eq!(restored.model().migrations, lab.model().migrations);
        assert_eq!(restored.donor(), lab.donor());
    }

    #[test]
    fn foreign_eth1_keeps_genome_with_local_identity_and_no_reimport() {
        let mut source = Bestiary::new(53, 32);
        let foreign_id = source.spawn(Kind::VerdantStag, 3, 3, land()).unwrap();
        let source_blueprint = &source.get(foreign_id).unwrap().organism().blueprint;
        let packet = source_blueprint.to_compact_bytes();
        let fitted = EntropyCell {
            temp_d10: (source.get(foreign_id).unwrap().organism().thermal_optimum_c * 10.0).round()
                as i16,
            ..land()
        };

        let mut target = Bestiary::new(801, 32);
        target.spawn(Kind::VerdantStag, 3, 3, fitted).unwrap();
        let native = target.encode();
        assert!(native.starts_with(b"ABG2"));
        assert_eq!(
            target.import_eth1(
                &packet,
                4,
                3,
                EntropyCell {
                    burning: true,
                    ..fitted
                }
            ),
            Err(BestiaryError::Unsuitable)
        );
        assert_eq!(
            target.import_eth1(&packet[..packet.len() - 1], 4, 3, fitted),
            Err(BestiaryError::InvalidGenome)
        );
        assert_eq!(target.encode(), native);

        let local_id = target.import_eth1(&packet, 4, 3, fitted).unwrap();
        assert_eq!(local_id, 2);
        assert_ne!(local_id, foreign_id);
        assert_eq!(
            target
                .get(local_id)
                .unwrap()
                .organism()
                .blueprint
                .to_compact_bytes(),
            packet
        );
        let saved = target.encode();
        assert!(saved.starts_with(b"ABG4"));
        let mut reopened = Bestiary::decode(&saved, 801, 32).unwrap();
        assert_eq!(reopened.encode(), saved);
        assert_eq!(
            reopened.import_eth1(&packet, 5, 3, fitted),
            Err(BestiaryError::DuplicateImport)
        );
        assert_eq!(reopened.encode(), saved);
        let mut wrong_receipt = saved.clone();
        *wrong_receipt.last_mut().unwrap() ^= 0x20;
        assert_eq!(
            Bestiary::decode(&wrong_receipt, 801, 32),
            Err(BestiaryError::InvalidSnapshot)
        );

        target
            .cast_affliction(local_id, AfflictionEffect::LanternSurge)
            .unwrap();
        reopened
            .cast_affliction(local_id, AfflictionEffect::LanternSurge)
            .unwrap();
        assert_eq!(Bestiary::decode(&target.encode(), 801, 32).unwrap(), target);
        for tick in 1..=200 {
            let hazard = EntropyCell {
                burning: true,
                ..fitted
            };
            assert_eq!(
                target.step(tick, |_, _| Some(hazard)),
                reopened.step(tick, |_, _| Some(hazard))
            );
        }
        assert!(target.get(local_id).is_none());
        assert_eq!(target.encode(), reopened.encode());
        let extinct = target.encode();
        let mut cold = Bestiary::decode(&extinct, 801, 32).unwrap();
        assert_eq!(
            cold.import_eth1(&packet, 4, 3, fitted),
            Err(BestiaryError::DuplicateImport)
        );
        assert_eq!(cold.encode(), extinct);
        assert_eq!(
            source.import_eth1(&packet, 7, 3, fitted),
            Err(BestiaryError::DuplicateImport)
        );
    }

    #[test]
    fn compatible_imported_parents_produce_a_native_child_with_original_lineages() {
        let mut source = Bestiary::new(177, 32);
        let mut target = Bestiary::new(201, 32);
        let mut ids = Vec::new();
        let mut lineages = Vec::new();
        for x in [2, 3] {
            let id = source.spawn(Kind::VerdantStag, x, 3, land()).unwrap();
            let parent = source.get(id).unwrap().organism();
            let site = EntropyCell {
                temp_d10: (parent.thermal_optimum_c * 10.0).round() as i16,
                ..land()
            };
            ids.push(
                target
                    .import_eth1(&parent.blueprint.to_compact_bytes(), x, 3, site)
                    .unwrap(),
            );
            lineages.push(parent.blueprint.genome.lineage_id);
        }
        let child = target.breed(ids[0], ids[1], 2, 3, land()).unwrap();
        let child = &target.get(child).unwrap().organism().blueprint;
        assert_eq!(child.key.world_seed, 201);
        assert_eq!(child.genome.parent_a, Some(lineages[0]));
        assert_eq!(child.genome.parent_b, Some(lineages[1]));
        assert_eq!(Bestiary::decode(&target.encode(), 201, 32).unwrap(), target);
    }

    #[test]
    fn wardlight_survives_one_real_hunt_without_keeping_prey_immortal() {
        let mut bank = Bestiary::new(989, 32);
        let prey = bank.spawn(Kind::VerdantStag, 8, 8, land()).unwrap();
        let hunter = bank.spawn(Kind::GloomStalker, 8, 8, land()).unwrap();
        let plain = bank.encode();
        assert_eq!(
            bank.cast_affliction(hunter, AfflictionEffect::Wardlight),
            Err(BestiaryError::Immune)
        );
        assert_eq!(bank.encode(), plain);
        bank.cast_affliction(prey, AfflictionEffect::Wardlight)
            .unwrap();
        let mut cold = Bestiary::decode(&bank.encode(), 989, 32).unwrap();
        let habitat = |x, y| ((x, y) == (8, 8)).then_some(land());
        let first = bank.step(1, habitat);
        assert_eq!(first, cold.step(1, habitat));
        assert_eq!((first.ward_blocks, first.hunted), (1, 0));
        assert!(bank.get(prey).unwrap().affliction().is_none());
        assert!(bank.get(hunter).unwrap().energy < 640);
        assert_eq!(bank.encode(), cold.encode());
        let second = bank.step(2, habitat);
        assert_eq!(second, cold.step(2, habitat));
        assert_eq!((second.ward_blocks, second.hunted), (0, 1));
        assert!(bank.get(prey).is_none());
    }

    #[test]
    fn dreamhold_persists_then_releases_but_never_stops_hazard_escape() {
        let mut bank = Bestiary::new(181, 32);
        let id = bank.spawn(Kind::VerdantStag, 8, 8, land()).unwrap();
        let mut active = bank.clone();
        bank.cast_affliction(id, AfflictionEffect::Dreamhold)
            .unwrap();
        let mut cold = Bestiary::decode(&bank.encode(), 181, 32).unwrap();
        let initial_position = (8, 8);
        let mut awake_moves = 0;
        for tick in 1..=16 {
            let report = bank.step(tick, |_, _| Some(land()));
            assert_eq!(report, cold.step(tick, |_, _| Some(land())));
            assert_eq!(report.moved, 0);
            awake_moves += active.step(tick, |_, _| Some(land())).moved;
        }
        assert!(awake_moves > 0);
        assert_eq!(bank.encode(), cold.encode());
        assert_eq!(
            (bank.get(id).unwrap().x, bank.get(id).unwrap().y),
            initial_position
        );
        assert!(bank.get(id).unwrap().affliction().is_none());
        assert!(bank.get(id).unwrap().energy > active.get(id).unwrap().energy);

        cold.cast_affliction(id, AfflictionEffect::Dreamhold)
            .unwrap();
        let result = cold.step(17, |x, y| {
            Some(EntropyCell {
                burning: (x, y) == initial_position,
                ..land()
            })
        });
        assert_eq!(result.moved, 1);
        assert!(cold.get(id).unwrap().affliction().is_some());
    }
}
