//! GENESIS Living Ecosystem & 4-Level Hierarchical LOD Simulation (`CHRONOS` /
//! `AEGIS` / `ORACLE` integration).
//!
//! Models multi-trophic feedback (flora, fungi, crystals, pollinators, herbivores,
//! myco-cultivators, lithovores, scavengers, predators) with **zero artificial
//! positive population floors**:
//! - Consumer guilds that fall below `CONSUMER_EXTINCTION_EPS` go genuinely extinct
//!   (`0.0`) and stay `0.0` permanently unless reintroduced via explicit
//!   [`EtheliaEcosystemWorld::recolonize_from_neighbor`] migration.
//! - Primary producers (`flora_biomass`, `fungi_biomass`) can collapse to `0.0` and
//!   only regerminate while their finite, depletable seed/spore banks hold viable stock.
//! - Supports exact integer population conservation and `identity_vault` preservation
//!   across every pairwise LOD transition (`L0 <-> L1 <-> L2 <-> L3`).
//! - `ORACLE` flight recording is strictly read-only (`oracle_enabled: false` and
//!   `true` produce bit-exact identical [`EtheliaEcosystemWorld::state_digest`]).

use crate::blueprint::{DietKind, RarityClass};
use crate::error::EtheliaError;
use eidolith::aegis_governor::AegisProfile;
use eidolith::oracle::{OracleFlightRecorder, OracleTickRecord, SubsystemTimingsUs};
use eidolith_prometheus::math::{clamp, SeedRng, TAU};
use std::collections::BTreeMap;

/// Below this individual count, a consumer guild undergoes Allee-threshold extinction (`0.0`).
pub const CONSUMER_EXTINCTION_EPS: f32 = 0.5;
/// Below this biomass, standing flora/fungi collapse to `0.0`.
pub const PRODUCER_EXTINCTION_EPS: f32 = 0.25;

/// Environmental stress regime governing productivity and collapse testing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EcosystemRegime {
    /// Balanced cycle with a mild recoverable drought pulse at ticks `600..680`.
    Normal,
    /// Configurable prolonged drought reducing primary productivity.
    SevereDrought { start_tick: u64, end_tick: u64, flora_factor: f32 },
    /// Total ecological collapse from `start_tick`: zero productivity, depleted seed/spore banks, zero geothermal seepage.
    CatastrophicCollapse { start_tick: u64 },
}

/// Logged extinction event when a guild or producer drops to exact `0.0`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtinctionEvent {
    pub tick: u64,
    pub guild: &'static str,
}

/// Logged explicit immigration/recolonization event from a neighboring region.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MigrationEvent {
    pub tick: u64,
    pub diet: DietKind,
    pub immigrants: f32,
    pub source_region: (i32, i32),
}

/// Four simulation levels from Section XVIII.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum SimLodLevel {
    Level0Dormant = 0,
    Level1RegionalEcology = 1,
    Level2ActiveIndividuals = 2,
    Level3FullArtistic = 3,
}

impl SimLodLevel {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Level0Dormant => "L0 Dormant",
            Self::Level1RegionalEcology => "L1 Regional Ecology",
            Self::Level2ActiveIndividuals => "L2 Active Individuals",
            Self::Level3FullArtistic => "L3 Full Artistic",
        }
    }

    pub const fn is_aggregate(self) -> bool {
        matches!(self, Self::Level0Dormant | Self::Level1RegionalEcology)
    }
}

/// Compact individual entity present when region runs at Level 2 or Level 3.
#[derive(Clone, Debug, PartialEq)]
pub struct ActiveEcoEntity {
    pub id: u64,
    pub species_idx: usize,
    pub diet: DietKind,
    pub is_named_or_rare: bool,
    pub rarity: RarityClass,
    pub x: f32,
    pub y: f32,
    pub energy: f32,
    pub trust_visitor: f32,
}

/// Snapshot of one epoch for visualization & ecological audit reports.
#[derive(Clone, Debug)]
pub struct EcosystemEpochSample {
    pub tick: u64,
    pub light_level: f32,
    pub flora_biomass: f32,
    pub fungi_biomass: f32,
    pub crystal_mass: f32,
    pub pollinator_pop: f32,
    pub herbivore_pop: f32,
    pub myco_pop: f32,
    pub lithovore_pop: f32,
    pub scavenger_pop: f32,
    pub predator_pop: f32,
}

const ALL_GUILD_DIETS: [DietKind; 6] = [
    DietKind::Pollinator,
    DietKind::Herbivore,
    DietKind::MycoCultivator,
    DietKind::Lithovore,
    DietKind::Scavenger,
    DietKind::Predator,
];

fn diet_to_species_idx(diet: DietKind) -> Option<usize> {
    ALL_GUILD_DIETS.iter().position(|&d| d == diet)
}

#[inline]
fn sanitize_pop(val: f32, eps: f32, cap: f32) -> f32 {
    if !val.is_finite() || val < eps {
        0.0
    } else if val > cap {
        cap
    } else {
        val
    }
}

/// Multi-trophic digital ecosystem supporting bounded Holling Type-II dynamics,
/// genuine extinction/collapse (zero artificial floors), explicit recolonization,
/// read-only `ORACLE` telemetry, and exact integer LOD fold/unfold conservation.
pub struct EtheliaEcosystemWorld {
    pub seed: u64,
    pub tick: u64,
    pub lod: SimLodLevel,
    pub regime: EcosystemRegime,
    pub aegis_profile: AegisProfile,
    pub oracle_enabled: bool,
    pub flora_biomass: f32,
    pub fungi_biomass: f32,
    pub crystal_mass: f32,
    pub flora_seed_bank: f32,
    pub fungi_spore_bank: f32,
    pub pollinator_pop: f32,
    pub herbivore_pop: f32,
    pub myco_pop: f32,
    pub lithovore_pop: f32,
    pub scavenger_pop: f32,
    pub predator_pop: f32,
    pub active_entities: Vec<ActiveEcoEntity>,
    pub identity_vault: BTreeMap<u64, ActiveEcoEntity>,
    pub aggregate_counts: BTreeMap<usize, u32>,
    pub extinctions: Vec<ExtinctionEvent>,
    pub migrations: Vec<MigrationEvent>,
    pub oracle: OracleFlightRecorder,
    pub history: Vec<EcosystemEpochSample>,
    next_entity_id: u64,
    rng: SeedRng,
}

impl EtheliaEcosystemWorld {
    pub fn new(seed: u64, aegis_profile: AegisProfile) -> Self {
        Self::with_config(seed, aegis_profile, EcosystemRegime::Normal, true)
    }

    pub fn with_config(
        seed: u64,
        aegis_profile: AegisProfile,
        regime: EcosystemRegime,
        oracle_enabled: bool,
    ) -> Self {
        let mut active_entities = Vec::new();
        let mut rng = SeedRng::new(seed ^ 0xEC05_1573);
        let mut id = 1u64;
        for (sp_idx, &diet) in ALL_GUILD_DIETS.iter().enumerate() {
            let count = if diet == DietKind::Predator { 3 } else { 8 };
            for i in 0..count {
                let rare = i == 0 && sp_idx == 2;
                active_entities.push(ActiveEcoEntity {
                    id,
                    species_idx: sp_idx,
                    diet,
                    is_named_or_rare: rare || (sp_idx == 1 && i == 0),
                    rarity: if rare { RarityClass::Mythic } else { RarityClass::Common },
                    x: rng.range(0.08, 0.92),
                    y: rng.range(0.25, 0.85),
                    energy: rng.range(0.55, 0.95),
                    trust_visitor: if rare { 0.05 } else { -0.10 },
                });
                id += 1;
            }
        }

        Self {
            seed,
            tick: 0,
            lod: SimLodLevel::Level2ActiveIndividuals,
            regime,
            aegis_profile,
            oracle_enabled,
            flora_biomass: 72.0,
            fungi_biomass: 54.0,
            crystal_mass: 68.0,
            flora_seed_bank: 12.0,
            fungi_spore_bank: 10.0,
            pollinator_pop: 26.0,
            herbivore_pop: 24.0,
            myco_pop: 18.0,
            lithovore_pop: 12.0,
            scavenger_pop: 14.0,
            predator_pop: 5.0,
            active_entities,
            identity_vault: BTreeMap::new(),
            aggregate_counts: BTreeMap::new(),
            extinctions: Vec::new(),
            migrations: Vec::new(),
            oracle: OracleFlightRecorder::new(128).expect("oracle ring"),
            history: Vec::with_capacity(256),
            next_entity_id: 10_000,
            rng,
        }
    }

    pub fn current_light_level(&self) -> f32 {
        let phase = (self.tick as f32 / 240.0) * TAU;
        clamp(0.52 + phase.sin() * 0.45, 0.08, 0.98)
    }

    /// Transition cleanly between any pair of LOD levels (`L0 <-> L1 <-> L2 <-> L3`),
    /// conserving exact integer counts and preserving all named/rare identities verbatim.
    pub fn transition_lod(&mut self, target: SimLodLevel) {
        if target.is_aggregate() {
            self.fold_to_lod(target);
        } else {
            self.unfold_to_lod(target);
        }
    }

    /// Fold active individuals down into compact L0/L1 regional statistics while
    /// preserving named/rare identities verbatim and conserving integer counts.
    pub fn fold_to_lod(&mut self, target: SimLodLevel) {
        if target.is_aggregate() && !self.active_entities.is_empty() {
            self.aggregate_counts.clear();
            for ent in self.active_entities.drain(..) {
                *self.aggregate_counts.entry(ent.species_idx).or_insert(0) += 1;
                if ent.is_named_or_rare {
                    self.identity_vault.insert(ent.id, ent);
                }
            }
        }
        self.lod = target;
    }

    /// Unfold aggregate region back to Level 2/3, restoring every preserved named/rare
    /// individual identically and regenerating exact integer anonymous counts.
    pub fn unfold_to_lod(&mut self, target: SimLodLevel) {
        if !target.is_aggregate() && self.active_entities.is_empty() && !self.aggregate_counts.is_empty() {
            let mut restored_per_sp: BTreeMap<usize, u32> = BTreeMap::new();
            let vault_items: Vec<ActiveEcoEntity> = self.identity_vault.values().cloned().collect();
            self.identity_vault.clear();
            for ent in vault_items {
                *restored_per_sp.entry(ent.species_idx).or_insert(0) += 1;
                self.active_entities.push(ent);
            }
            for (&sp_idx, &total_cnt) in &self.aggregate_counts {
                let already = restored_per_sp.get(&sp_idx).copied().unwrap_or(0);
                let missing = total_cnt.saturating_sub(already);
                let diet = ALL_GUILD_DIETS[sp_idx % ALL_GUILD_DIETS.len()];
                for _ in 0..missing {
                    let id = self.next_entity_id;
                    self.next_entity_id += 1;
                    self.active_entities.push(ActiveEcoEntity {
                        id,
                        species_idx: sp_idx,
                        diet,
                        is_named_or_rare: false,
                        rarity: RarityClass::Common,
                        x: self.rng.range(0.08, 0.92),
                        y: self.rng.range(0.25, 0.85),
                        energy: 0.72,
                        trust_visitor: 0.0,
                    });
                }
            }
            self.aggregate_counts.clear();
        }
        self.lod = target;
    }

    pub fn total_tracked_individuals(&self) -> u32 {
        if !self.active_entities.is_empty() {
            self.active_entities.len() as u32
        } else {
            self.aggregate_counts.values().sum()
        }
    }

    /// Explicitly recolonize a guild from a neighboring region (the ONLY valid mechanism
    /// for bringing an extinct consumer population back above `0.0`).
    pub fn recolonize_from_neighbor(
        &mut self,
        diet: DietKind,
        immigrants: f32,
        source_region: (i32, i32),
    ) -> Result<u32, EtheliaError> {
        if !immigrants.is_finite() || immigrants <= 0.0 || immigrants > 50.0 {
            return Err(EtheliaError::InvalidParameter {
                field: "immigrants",
                detail: format!("must be finite and in (0, 50], got {immigrants}"),
            });
        }
        let sp_idx = diet_to_species_idx(diet).ok_or_else(|| EtheliaError::InvalidParameter {
            field: "diet",
            detail: format!("guild {:?} not modeled in ecosystem", diet),
        })?;
        match diet {
            DietKind::Pollinator => self.pollinator_pop = (self.pollinator_pop + immigrants).min(65.0),
            DietKind::Herbivore => self.herbivore_pop = (self.herbivore_pop + immigrants).min(65.0),
            DietKind::MycoCultivator => self.myco_pop = (self.myco_pop + immigrants).min(52.0),
            DietKind::Lithovore => self.lithovore_pop = (self.lithovore_pop + immigrants).min(40.0),
            DietKind::Scavenger => self.scavenger_pop = (self.scavenger_pop + immigrants).min(42.0),
            DietKind::Predator => self.predator_pop = (self.predator_pop + immigrants).min(24.0),
            _ => unreachable!(),
        }
        let added = immigrants.round().max(1.0) as u32;
        if self.lod.is_aggregate() {
            *self.aggregate_counts.entry(sp_idx).or_insert(0) += added;
        } else {
            for _ in 0..added {
                let id = self.next_entity_id;
                self.next_entity_id += 1;
                self.active_entities.push(ActiveEcoEntity {
                    id,
                    species_idx: sp_idx,
                    diet,
                    is_named_or_rare: false,
                    rarity: RarityClass::Common,
                    x: self.rng.range(0.08, 0.92),
                    y: self.rng.range(0.25, 0.85),
                    energy: 0.80,
                    trust_visitor: 0.0,
                });
            }
        }
        self.migrations.push(MigrationEvent {
            tick: self.tick,
            diet,
            immigrants,
            source_region,
        });
        Ok(added)
    }

    fn record_extinction_if_new(&mut self, guild: &'static str, before: f32, after: f32) {
        if before > 0.0 && after == 0.0 {
            self.extinctions.push(ExtinctionEvent { tick: self.tick, guild });
        }
    }

    /// Advance one deterministic tick with genuine Holling Type-II trophic dynamics
    /// and zero artificial positive lower clamps.
    pub fn step_tick(&mut self) {
        let t0 = if self.oracle_enabled { Some(std::time::Instant::now()) } else { None };
        self.tick += 1;
        let light = self.current_light_level();

        let (flora_env_factor, fungi_env_factor, seepage_rate, collapse_active) = match self.regime {
            EcosystemRegime::Normal => {
                let drought = if (600..680).contains(&self.tick) { 0.45 } else { 1.0 };
                (drought, 1.0, 0.014, false)
            }
            EcosystemRegime::SevereDrought { start_tick, end_tick, flora_factor } => {
                if (start_tick..end_tick).contains(&self.tick) {
                    (flora_factor.clamp(0.0, 1.0), 0.35, 0.014, false)
                } else {
                    (1.0, 1.0, 0.014, false)
                }
            }
            EcosystemRegime::CatastrophicCollapse { start_tick } => {
                if self.tick >= start_tick {
                    (0.0, 0.0, 0.0, true)
                } else {
                    (1.0, 1.0, 0.014, false)
                }
            }
        };

        let (b_flora, b_fungi, b_crys) = (self.flora_biomass, self.fungi_biomass, self.crystal_mass);
        let (b_poll, b_herb, b_myco, b_lith, b_scav, b_pred) = (
            self.pollinator_pop,
            self.herbivore_pop,
            self.myco_pop,
            self.lithovore_pop,
            self.scavenger_pop,
            self.predator_pop,
        );

        // If catastrophic collapse is active, seed/spore banks sterilize and baseline mortality spikes.
        if collapse_active {
            self.flora_seed_bank = (self.flora_seed_bank - 0.5).max(0.0);
            self.fungi_spore_bank = (self.fungi_spore_bank - 0.5).max(0.0);
        }

        // 1. Flora grows from sunlight + pollination boost (zero growth if biomass == 0.0).
        let poll_boost = 1.0 + (b_poll / 50.0).min(0.65);
        let flora_growth = if b_flora > 0.0 {
            0.052 * light * flora_env_factor * poll_boost * b_flora * (1.0 - b_flora / 120.0)
        } else {
            0.0
        };
        let flora_senescence = if collapse_active { b_flora * 0.08 } else { 0.0 };
        let graze = 0.072 * b_herb * b_flora / (26.0 + b_flora);
        self.flora_biomass = sanitize_pop(
            b_flora + flora_growth - graze * 0.42 - flora_senescence,
            PRODUCER_EXTINCTION_EPS,
            120.0,
        );
        // Biologically explicit germination from finite, depletable seed bank only.
        if self.flora_biomass == 0.0
            && !collapse_active
            && self.flora_seed_bank >= 1.0
            && flora_env_factor >= 0.85
            && light >= 0.55
        {
            let sprout = self.flora_seed_bank.min(3.0);
            self.flora_seed_bank -= sprout;
            self.flora_biomass = sprout;
        }

        // 2. Fungal garden grows strongly in dim cycles + Myco-Cultivator care.
        let myco_care = 1.0 + (b_myco / 35.0).min(0.55);
        let fungi_growth = if b_fungi > 0.0 {
            0.042 * (1.28 - light * 0.62) * fungi_env_factor * myco_care * b_fungi * (1.0 - b_fungi / 100.0)
        } else {
            0.0
        };
        let fungi_senescence = if collapse_active { b_fungi * 0.08 } else { 0.0 };
        let myco_feed = 0.015 * b_myco * b_fungi / (18.0 + b_fungi);
        self.fungi_biomass = sanitize_pop(
            b_fungi + fungi_growth - myco_feed - fungi_senescence,
            PRODUCER_EXTINCTION_EPS,
            100.0,
        );
        if self.fungi_biomass == 0.0
            && !collapse_active
            && self.fungi_spore_bank >= 1.0
            && fungi_env_factor >= 0.80
            && light <= 0.45
        {
            let sprout = self.fungi_spore_bank.min(2.5);
            self.fungi_spore_bank -= sprout;
            self.fungi_biomass = sprout;
        }

        // 3. Crystalline deposits regenerate slowly via geothermal seepage.
        let cry_growth = if b_crys > 0.0 {
            seepage_rate * b_crys * (1.0 - b_crys / 90.0)
        } else {
            0.0
        };
        let cry_loss = if collapse_active { b_crys * 0.06 } else { 0.0 };
        let cry_eat = 0.011 * b_lith * b_crys / (20.0 + b_crys);
        self.crystal_mass = sanitize_pop(b_crys + cry_growth - cry_eat - cry_loss, PRODUCER_EXTINCTION_EPS, 90.0);

        // 4. Consumers: ALL birth/growth terms are strictly proportional to current pop!
        //    Once a consumer hits 0.0, it remains 0.0 unless explicitly recolonized.
        let starv_mult = if collapse_active { 3.5 } else { 1.0 };
        let poll_d = b_poll * (0.036 * (b_flora / 62.0) - 0.018 * starv_mult - 0.0004 * b_poll);
        let pred_eat = 0.095 * b_pred * b_herb / (22.0 + b_herb);
        let herb_d = b_herb * (0.048 * (b_flora / 50.0) - 0.016 * starv_mult - 0.0006 * b_herb)
            - pred_eat * 0.48;
        let myco_d = b_myco * (0.038 * (b_fungi / 48.0) - 0.016 * starv_mult - 0.0006 * b_myco);
        let lith_d = b_lith * (0.034 * (b_crys / 56.0) - 0.015 * starv_mult - 0.0008 * b_lith);
        // Scavenger growth depends on available detritus per capita AND current scavenger_pop.
        let detritus = (graze * 0.35 + pred_eat * 0.65 + (b_flora + b_fungi) * 0.008).max(0.0);
        let scav_d = b_scav * (0.022 * detritus / (0.65 + 0.12 * b_scav) - 0.012 * starv_mult - 0.0004 * b_scav);
        let pred_d = pred_eat * 0.42 - 0.019 * starv_mult * b_pred;

        self.pollinator_pop = sanitize_pop(b_poll + poll_d * 0.45, CONSUMER_EXTINCTION_EPS, 65.0);
        self.herbivore_pop = sanitize_pop(b_herb + herb_d * 0.45, CONSUMER_EXTINCTION_EPS, 65.0);
        self.myco_pop = sanitize_pop(b_myco + myco_d * 0.45, CONSUMER_EXTINCTION_EPS, 52.0);
        self.lithovore_pop = sanitize_pop(b_lith + lith_d * 0.45, CONSUMER_EXTINCTION_EPS, 40.0);
        self.scavenger_pop = sanitize_pop(b_scav + scav_d * 0.45, CONSUMER_EXTINCTION_EPS, 42.0);
        self.predator_pop = sanitize_pop(b_pred + pred_d * 0.45, CONSUMER_EXTINCTION_EPS, 24.0);

        self.record_extinction_if_new("flora", b_flora, self.flora_biomass);
        self.record_extinction_if_new("fungi", b_fungi, self.fungi_biomass);
        self.record_extinction_if_new("crystal", b_crys, self.crystal_mass);
        self.record_extinction_if_new("pollinator", b_poll, self.pollinator_pop);
        self.record_extinction_if_new("herbivore", b_herb, self.herbivore_pop);
        self.record_extinction_if_new("myco", b_myco, self.myco_pop);
        self.record_extinction_if_new("lithovore", b_lith, self.lithovore_pop);
        self.record_extinction_if_new("scavenger", b_scav, self.scavenger_pop);
        self.record_extinction_if_new("predator", b_pred, self.predator_pop);

        // 5. Move active individuals deterministically inside habitat suitability bands.
        let speed = match self.lod {
            SimLodLevel::Level3FullArtistic => 0.014,
            SimLodLevel::Level2ActiveIndividuals => 0.010,
            _ => 0.0,
        };
        if speed > 0.0 {
            let max_active = self.aegis_profile.ceilings().max_particles.min(256) as usize;
            for ent in self.active_entities.iter_mut().take(max_active) {
                let target_x = match ent.diet {
                    DietKind::Pollinator => 0.28,
                    DietKind::Herbivore => 0.38,
                    DietKind::MycoCultivator => 0.62,
                    DietKind::Lithovore => 0.82,
                    DietKind::Scavenger => 0.50,
                    _ => 0.44,
                };
                let drift = (target_x - ent.x) * 0.025 + self.rng.signed() * speed;
                ent.x = clamp(ent.x + drift, 0.05, 0.95);
                ent.y = clamp(ent.y + self.rng.signed() * speed * 0.6, 0.18, 0.88);
            }
        }

        if self.tick == 1 || self.tick % 20 == 0 {
            self.history.push(EcosystemEpochSample {
                tick: self.tick,
                light_level: light,
                flora_biomass: self.flora_biomass,
                fungi_biomass: self.fungi_biomass,
                crystal_mass: self.crystal_mass,
                pollinator_pop: self.pollinator_pop,
                herbivore_pop: self.herbivore_pop,
                myco_pop: self.myco_pop,
                lithovore_pop: self.lithovore_pop,
                scavenger_pop: self.scavenger_pop,
                predator_pop: self.predator_pop,
            });
        }

        if let Some(start) = t0 {
            let elapsed_us = start.elapsed().as_micros() as u64;
            if self.tick % 16 == 0 {
                let rec = OracleTickRecord {
                    tick: self.tick,
                    timings: SubsystemTimingsUs {
                        genesis_us: elapsed_us,
                        total_tick_us: elapsed_us,
                        ..SubsystemTimingsUs::default()
                    },
                    tracked_alloc_bytes: (self.active_entities.len()
                        * std::mem::size_of::<ActiveEcoEntity>()
                        + self.history.len() * std::mem::size_of::<EcosystemEpochSample>())
                        as u64,
                    active_regions_full: u32::from(self.lod == SimLodLevel::Level3FullArtistic),
                    active_regions_reduced: u32::from(
                        self.lod == SimLodLevel::Level2ActiveIndividuals,
                    ),
                    active_regions_aggregate: u32::from(
                        self.lod == SimLodLevel::Level1RegionalEcology,
                    ),
                    active_regions_dormant: u32::from(self.lod == SimLodLevel::Level0Dormant),
                    aegis_profile_u8: self.aegis_profile as u8,
                    ..OracleTickRecord::default()
                };
                self.oracle.push(rec);
            }
        }
    }

    /// Strictly deterministic state digest independent of wall-clock timings and `ORACLE`.
    pub fn state_digest(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        for v in [
            self.flora_biomass,
            self.fungi_biomass,
            self.crystal_mass,
            self.flora_seed_bank,
            self.fungi_spore_bank,
            self.pollinator_pop,
            self.herbivore_pop,
            self.myco_pop,
            self.lithovore_pop,
            self.scavenger_pop,
            self.predator_pop,
        ] {
            for b in v.to_bits().to_le_bytes() {
                h ^= u64::from(b);
                h = h.wrapping_mul(0x0100_0000_01b3);
            }
        }
        h
    }
}
