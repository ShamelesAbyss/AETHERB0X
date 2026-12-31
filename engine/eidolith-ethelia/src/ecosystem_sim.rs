//! GENESIS Living Ecosystem & 4-Level Hierarchical LOD Simulation (`CHRONOS` /
//! `AEGIS` / `ORACLE` integration).
//!
//! Models multi-trophic feedback (flora, pollinators, herbivores, myco-cultivators,
//! lithovores, scavengers, omnivores, predators), diurnal illumination cycles,
//! regional carrying capacity, natural recolonization, exact integer population
//! conservation across LOD fold/unfold transitions, and `PersistentIdentityVault`
//! protection for named companions and rare discoveries.

use crate::blueprint::{DietKind, RarityClass};
use eidolith::aegis_governor::AegisProfile;
use eidolith::oracle::{OracleFlightRecorder, OracleTickRecord, SubsystemTimingsUs};
use eidolith_prometheus::math::{clamp, SeedRng, TAU};
use std::collections::BTreeMap;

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

/// Multi-trophic digital ecosystem supporting bounded Holling Type-II dynamics
/// plus exact integer LOD fold/unfold conservation.
pub struct EtheliaEcosystemWorld {
    pub seed: u64,
    pub tick: u64,
    pub lod: SimLodLevel,
    pub aegis_profile: AegisProfile,
    pub flora_biomass: f32,
    pub fungi_biomass: f32,
    pub crystal_mass: f32,
    pub pollinator_pop: f32,
    pub herbivore_pop: f32,
    pub myco_pop: f32,
    pub lithovore_pop: f32,
    pub scavenger_pop: f32,
    pub predator_pop: f32,
    pub active_entities: Vec<ActiveEcoEntity>,
    pub identity_vault: BTreeMap<u64, ActiveEcoEntity>,
    pub aggregate_counts: BTreeMap<usize, u32>,
    pub oracle: OracleFlightRecorder,
    pub history: Vec<EcosystemEpochSample>,
    rng: SeedRng,
}

impl EtheliaEcosystemWorld {
    pub fn new(seed: u64, aegis_profile: AegisProfile) -> Self {
        let mut active_entities = Vec::new();
        let diets = [
            DietKind::Pollinator,
            DietKind::Herbivore,
            DietKind::MycoCultivator,
            DietKind::Lithovore,
            DietKind::Scavenger,
            DietKind::Predator,
        ];
        let mut rng = SeedRng::new(seed ^ 0xEC05_1573);
        let mut id = 1u64;
        for (sp_idx, &diet) in diets.iter().enumerate() {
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
            aegis_profile,
            flora_biomass: 72.0,
            fungi_biomass: 54.0,
            crystal_mass: 68.0,
            pollinator_pop: 26.0,
            herbivore_pop: 24.0,
            myco_pop: 18.0,
            lithovore_pop: 12.0,
            scavenger_pop: 14.0,
            predator_pop: 5.0,
            active_entities,
            identity_vault: BTreeMap::new(),
            aggregate_counts: BTreeMap::new(),
            oracle: OracleFlightRecorder::new(128).expect("oracle ring"),
            history: Vec::with_capacity(256),
            rng,
        }
    }

    pub fn current_light_level(&self) -> f32 {
        let phase = (self.tick as f32 / 240.0) * TAU;
        clamp(0.52 + phase.sin() * 0.45, 0.08, 0.98)
    }

    /// Fold active individuals down into compact L0/L1 regional statistics while
    /// preserving named/rare identities verbatim and conserving integer counts.
    pub fn fold_to_lod(&mut self, target: SimLodLevel) {
        if matches!(target, SimLodLevel::Level0Dormant | SimLodLevel::Level1RegionalEcology)
            && !self.active_entities.is_empty()
        {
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
        if matches!(target, SimLodLevel::Level2ActiveIndividuals | SimLodLevel::Level3FullArtistic)
            && self.active_entities.is_empty()
            && !self.aggregate_counts.is_empty()
        {
            let mut restored_per_sp: BTreeMap<usize, u32> = BTreeMap::new();
            let vault_items: Vec<ActiveEcoEntity> = self.identity_vault.values().cloned().collect();
            self.identity_vault.clear();
            for ent in vault_items {
                *restored_per_sp.entry(ent.species_idx).or_insert(0) += 1;
                self.active_entities.push(ent);
            }
            let diets = [
                DietKind::Pollinator,
                DietKind::Herbivore,
                DietKind::MycoCultivator,
                DietKind::Lithovore,
                DietKind::Scavenger,
                DietKind::Predator,
            ];
            let mut next_id = 10_000 + self.tick * 100;
            for (&sp_idx, &total_cnt) in &self.aggregate_counts {
                let already = restored_per_sp.get(&sp_idx).copied().unwrap_or(0);
                let missing = total_cnt.saturating_sub(already);
                let diet = diets[sp_idx % diets.len()];
                for _ in 0..missing {
                    self.active_entities.push(ActiveEcoEntity {
                        id: next_id,
                        species_idx: sp_idx,
                        diet,
                        is_named_or_rare: false,
                        rarity: RarityClass::Common,
                        x: self.rng.range(0.08, 0.92),
                        y: self.rng.range(0.25, 0.85),
                        energy: 0.72,
                        trust_visitor: 0.0,
                    });
                    next_id += 1;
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

    /// Advance one deterministic tick with bounded Holling Type-II trophic dynamics.
    pub fn step_tick(&mut self) {
        let t0 = std::time::Instant::now();
        self.tick += 1;
        let light = self.current_light_level();

        // Optional habitat pulse perturbation around ticks 600..680 to demonstrate resilience!
        let drought = if (600..680).contains(&self.tick) { 0.45 } else { 1.0 };

        // 1. Flora grows from sunlight + mutualistic pollination boost
        let poll_boost = 1.0 + (self.pollinator_pop / 50.0).min(0.65);
        let flora_growth = 0.048 * light * drought * poll_boost * self.flora_biomass * (1.0 - self.flora_biomass / 120.0);
        let graze = 0.095 * self.herbivore_pop * self.flora_biomass / (28.0 + self.flora_biomass);
        self.flora_biomass = clamp(self.flora_biomass + flora_growth - graze * 0.45, 8.0, 120.0);

        // 2. Fungal garden grows strongly in dim/night cycles + Myco-Cultivator care
        let myco_care = 1.0 + (self.myco_pop / 35.0).min(0.55);
        let fungi_growth = 0.036 * (1.25 - light * 0.65) * myco_care * self.fungi_biomass * (1.0 - self.fungi_biomass / 100.0);
        let myco_feed = 0.012 * self.myco_pop * self.fungi_biomass / (18.0 + self.fungi_biomass);
        self.fungi_biomass = clamp(self.fungi_biomass + fungi_growth - myco_feed, 10.0, 100.0);

        // 3. Crystalline deposits regenerate slowly via geothermal seepage
        let cry_growth = 0.014 * self.crystal_mass * (1.0 - self.crystal_mass / 90.0);
        let cry_eat = 0.011 * self.lithovore_pop * self.crystal_mass / (20.0 + self.crystal_mass);
        self.crystal_mass = clamp(self.crystal_mass + cry_growth - cry_eat, 12.0, 90.0);

        // 4. Consumers (coupled predator-prey Lotka-Volterra/Holling II oscillation + drought response)
        let poll_d = 0.030 * (self.flora_biomass / 68.0) * self.pollinator_pop - 0.020 * self.pollinator_pop - 0.0003 * self.pollinator_pop * self.pollinator_pop;
        let pred_eat = 0.145 * self.predator_pop * self.herbivore_pop / (18.0 + self.herbivore_pop);
        let herb_d = 0.056 * (self.flora_biomass / 52.0) * self.herbivore_pop - 0.018 * self.herbivore_pop - pred_eat * 0.65 - 0.0005 * self.herbivore_pop * self.herbivore_pop;
        let myco_d = 0.040 * (self.fungi_biomass / 50.0) * self.myco_pop * 0.5 - 0.019 * self.myco_pop;
        let lith_d = 0.030 * (self.crystal_mass / 60.0) * self.lithovore_pop * 0.5 - 0.016 * self.lithovore_pop;
        let scav_d = 0.024 * ((graze * 0.25 + pred_eat * 0.5) - self.scavenger_pop * 0.025) * 4.0;
        let pred_d = pred_eat * 0.48 - 0.032 * self.predator_pop;

        self.pollinator_pop = clamp(self.pollinator_pop + poll_d * 0.5, 4.0, 58.0);
        self.herbivore_pop = clamp(self.herbivore_pop + herb_d * 0.55, 5.0, 56.0);
        self.myco_pop = clamp(self.myco_pop + myco_d * 0.5, 4.0, 44.0);
        self.lithovore_pop = clamp(self.lithovore_pop + lith_d * 0.5, 3.0, 32.0);
        self.scavenger_pop = clamp(self.scavenger_pop + scav_d * 0.35, 3.0, 34.0);
        self.predator_pop = clamp(self.predator_pop + pred_d * 0.55, 1.5, 18.0);

        // 5. Move active individuals deterministically inside habitat suitability bands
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

        let elapsed_us = t0.elapsed().as_micros() as u64;
        if self.tick % 16 == 0 {
            let rec = OracleTickRecord {
                tick: self.tick,
                timings: SubsystemTimingsUs { genesis_us: elapsed_us, total_tick_us: elapsed_us, ..SubsystemTimingsUs::default() },
                tracked_alloc_bytes: (self.active_entities.len() * std::mem::size_of::<ActiveEcoEntity>()
                    + self.history.len() * std::mem::size_of::<EcosystemEpochSample>()) as u64,
                active_regions_full: u32::from(self.lod == SimLodLevel::Level3FullArtistic),
                active_regions_reduced: u32::from(self.lod == SimLodLevel::Level2ActiveIndividuals),
                active_regions_aggregate: u32::from(self.lod == SimLodLevel::Level1RegionalEcology),
                active_regions_dormant: u32::from(self.lod == SimLodLevel::Level0Dormant),
                aegis_profile_u8: self.aegis_profile as u8,
                ..OracleTickRecord::default()
            };
            self.oracle.push(rec);
        }
    }

    pub fn state_digest(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        for v in [
            self.flora_biomass,
            self.fungi_biomass,
            self.crystal_mass,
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
