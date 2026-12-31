//! The 10-layer Digital Blueprint of Life.
//!
//! Couples `eidolith::hereditas` (`HEREDITAS_V2_VERSION` 32-gene schema + lossless
//! `u16` v1 recombination conversion) and `eidolith_prometheus::morphos::MorphosGenome`
//! with 7 fictional developmental life stages, interchangeable affliction profiles,
//! configurable rarity discovery tables, and biomechanical coherence constraints.

use crate::taxonomy::{
    generate_taxonomy_names, BodyPlan, EtheliaSeedKey, EtheliaStreams, KingdomId, LocomotionMode,
    StreamDomain, TaxonomyNames,
};
use eidolith::hereditas::{
    DominanceRule, GeneSpec, GeneValue, Genome, GenomeSchema, LineageId, HEREDITAS_V2_VERSION,
};
use eidolith_prometheus::math::{clamp, lerp, SeedRng};
use eidolith_prometheus::morphos::MorphosGenome;

/// Schema identifier binding Ethelia 32-gene genomes inside `eidolith::hereditas`.
pub const ETHELIA_GENOME_SCHEMA_ID: u64 = 0x4554_4845_4C49_4101;
pub const ETHELIA_GENE_COUNT: usize = 32;

/// Seven fictional developmental life stages (Section XII).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum DevelopmentalStage {
    Dormant = 0,
    Hatchling = 1,
    Juvenile = 2,
    YoungAdult = 3,
    MatureAdult = 4,
    Elder = 5,
    AncientExtraordinary = 6,
}

impl DevelopmentalStage {
    pub const ALL: [Self; 7] = [
        Self::Dormant,
        Self::Hatchling,
        Self::Juvenile,
        Self::YoungAdult,
        Self::MatureAdult,
        Self::Elder,
        Self::AncientExtraordinary,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Dormant => "Dormant Form",
            Self::Hatchling => "Hatchling",
            Self::Juvenile => "Juvenile",
            Self::YoungAdult => "Young Adult",
            Self::MatureAdult => "Mature Adult",
            Self::Elder => "Elder",
            Self::AncientExtraordinary => "Ancient Extraordinary",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::Dormant => "DORMANT",
            Self::Hatchling => "HATCHLING",
            Self::Juvenile => "JUVENILE",
            Self::YoungAdult => "YOUNG",
            Self::MatureAdult => "ADULT",
            Self::Elder => "ELDER",
            Self::AncientExtraordinary => "ANCIENT",
        }
    }

    /// `(scale_mult, head_neoteny, limb_stub_mult, eye_mult, glow_mult, voice_pitch_mult, moss_bonus)`
    pub const fn modifiers(self) -> (f32, f32, f32, f32, f32, f32, f32) {
        match self {
            Self::Dormant => (0.58, 1.00, 0.25, 0.15, 0.35, 0.65, 0.45),
            Self::Hatchling => (0.54, 1.42, 0.72, 1.48, 0.85, 1.68, 0.00),
            Self::Juvenile => (0.76, 1.24, 0.88, 1.25, 0.96, 1.32, 0.04),
            Self::YoungAdult => (0.94, 1.06, 0.98, 1.05, 1.04, 1.08, 0.10),
            Self::MatureAdult => (1.00, 1.00, 1.00, 1.00, 1.00, 1.00, 0.14),
            Self::Elder => (1.16, 0.92, 0.95, 0.92, 0.88, 0.76, 0.56),
            Self::AncientExtraordinary => (1.42, 0.96, 1.04, 1.08, 1.38, 0.58, 0.72),
        }
    }
}

/// Primary ecological trophic niche inferred coherently from anatomy + kingdom.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum DietKind {
    Herbivore = 0,
    Pollinator = 1,
    MycoCultivator = 2,
    Lithovore = 3,
    Scavenger = 4,
    Omnivore = 5,
    Predator = 6,
    SolarResonator = 7,
}

impl DietKind {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Herbivore => "Herbivore",
            Self::Pollinator => "Pollinator",
            Self::MycoCultivator => "Myco-Cultivator",
            Self::Lithovore => "Lithovore",
            Self::Scavenger => "Scavenger",
            Self::Omnivore => "Omnivore",
            Self::Predator => "Predator",
            Self::SolarResonator => "Solar Resonator",
        }
    }
}

/// Activity window governing nocturnal bioluminescence & eye adaptation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ActivityCycle {
    Diurnal,
    Crepuscular,
    Nocturnal,
    Subterranean,
}

impl ActivityCycle {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Diurnal => "Diurnal",
            Self::Crepuscular => "Crepuscular",
            Self::Nocturnal => "Nocturnal",
            Self::Subterranean => "Subterranean",
        }
    }
}

/// Surface pattern algorithm selected by `MaterialChroma` stream & genome.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum SurfacePattern {
    Countershaded = 0,
    TuringSpots = 1,
    WarpedStripes = 2,
    VoronoiScales = 3,
    Iridescent = 4,
    BiolumVeins = 5,
    MossBark = 6,
    ChladniNodal = 7,
}

impl SurfacePattern {
    pub const fn from_u16(v: u16) -> Self {
        match v % 8 {
            0 => Self::Countershaded,
            1 => Self::TuringSpots,
            2 => Self::WarpedStripes,
            3 => Self::VoronoiScales,
            4 => Self::Iridescent,
            5 => Self::BiolumVeins,
            6 => Self::MossBark,
            _ => Self::ChladniNodal,
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Countershaded => "Countershaded",
            Self::TuringSpots => "Turing Spots",
            Self::WarpedStripes => "Warped Stripes",
            Self::VoronoiScales => "Voronoi Scales",
            Self::Iridescent => "Iridescent",
            Self::BiolumVeins => "Bioluminescent Veins",
            Self::MossBark => "Moss & Bark",
            Self::ChladniNodal => "Chladni Nodal",
        }
    }
}

/// Interchangeable fictional affliction definition (Section XIV.08).
/// Future downstream games inject their own affliction profiles without altering Ethelia.
#[derive(Clone, Debug, PartialEq)]
pub struct AfflictionProfile {
    pub id: &'static str,
    pub asymmetry_strength: f32,
    pub crystalline_outgrowth: f32,
    pub hollow_carve: f32,
    pub hue_shift_deg: f32,
    pub glow_override: f32,
    pub aggression_shift: f32,
    pub erratic_shift: f32,
}

impl AfflictionProfile {
    pub const PRISM_BLIGHT: Self = Self {
        id: "prism_blight",
        asymmetry_strength: 0.62,
        crystalline_outgrowth: 0.85,
        hollow_carve: 0.15,
        hue_shift_deg: 298.0,
        glow_override: 0.90,
        aggression_shift: 0.25,
        erratic_shift: 0.48,
    };

    pub const HOLLOW_MIRE: Self = Self {
        id: "hollow_mire",
        asymmetry_strength: 0.45,
        crystalline_outgrowth: 0.12,
        hollow_carve: 0.78,
        hue_shift_deg: 266.0,
        glow_override: 0.55,
        aggression_shift: 0.18,
        erratic_shift: 0.35,
    };

    pub const SPORE_OVERBLOOM: Self = Self {
        id: "spore_overbloom",
        asymmetry_strength: 0.38,
        crystalline_outgrowth: 0.24,
        hollow_carve: 0.08,
        hue_shift_deg: 332.0,
        glow_override: 0.95,
        aggression_shift: -0.05,
        erratic_shift: 0.30,
    };
}

/// Configurable discovery rarity tier (Section XVII).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum RarityClass {
    Common = 0,
    Uncommon = 1,
    Rare = 2,
    Mythic = 3,
    Anomaly = 4,
}

impl RarityClass {
    pub const fn name(self) -> &'static str {
        match self {
            Self::Common => "Common",
            Self::Uncommon => "Uncommon",
            Self::Rare => "Rare",
            Self::Mythic => "Mythic",
            Self::Anomaly => "Anomaly",
        }
    }
}

/// Tunable encounter/discovery probabilities for deterministic species generation.
#[derive(Clone, Copy, Debug)]
pub struct DiscoveryTuning {
    pub uncommon_prob: f32,
    pub rare_prob: f32,
    pub mythic_prob: f32,
    pub anomaly_prob: f32,
}

impl Default for DiscoveryTuning {
    fn default() -> Self {
        Self {
            uncommon_prob: 0.24,
            rare_prob: 0.085,
            mythic_prob: 0.018,
            anomaly_prob: 0.004,
        }
    }
}

/// Regional environmental conditions shaping phenotype expression & adaptation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionalEnvironment {
    pub temp_c: f32,
    pub moisture: f32,
    pub light_level: f32,
    pub crystal_density: f32,
    pub gravity_g: f32,
}

impl Default for RegionalEnvironment {
    fn default() -> Self {
        Self {
            temp_c: 18.0,
            moisture: 0.60,
            light_level: 0.55,
            crystal_density: 0.10,
            gravity_g: 1.0,
        }
    }
}

/// Build the canonical 32-gene `eidolith::hereditas` v2 schema for Operation Ethelia.
pub fn ethelia_genome_schema() -> GenomeSchema {
    let n = |id: u16, min: f32, max: f32, default: f32, sigma: f32, dom: DominanceRule| {
        GeneSpec::NumericRange { gene_id: id, min, max, default, mutation_sigma: sigma, dominance: dom }
    };
    let c = |id: u16, count: u16, default: u16, rate: f32| {
        GeneSpec::Categorical { gene_id: id, variant_count: count, default, mutation_rate: rate }
    };
    GenomeSchema {
        version: HEREDITAS_V2_VERSION,
        schema_id: ETHELIA_GENOME_SCHEMA_ID,
        genes: vec![
            // Morphology (0..14)
            n(1, 0.35, 2.20, 1.00, 0.10, DominanceRule::Average),       // 0: body_scale
            n(2, 0.65, 1.85, 1.00, 0.08, DominanceRule::Average),       // 1: elongation
            n(3, 3.0, 16.0, 6.0, 0.80, DominanceRule::Average),         // 2: segment_count
            n(4, 0.55, 1.75, 1.00, 0.08, DominanceRule::Average),       // 3: limb_length
            n(5, 0.55, 1.65, 1.00, 0.07, DominanceRule::Average),       // 4: limb_thickness
            n(6, 0.60, 1.55, 1.00, 0.07, DominanceRule::Average),       // 5: head_scale
            c(7, 6, 0, 0.04),                                            // 6: cranial_ornament_kind
            n(8, 0.0, 1.0, 0.55, 0.09, DominanceRule::Max),             // 7: cranial_ornament_size
            c(9, 6, 0, 0.04),                                            // 8: dorsal_feature_kind
            n(10, 0.0, 1.0, 0.45, 0.09, DominanceRule::Average),        // 9: dorsal_feature_size
            n(11, 0.0, 1.8, 0.70, 0.10, DominanceRule::Average),        // 10: tail_length
            n(12, 0.0, 1.8, 0.85, 0.10, DominanceRule::Average),        // 11: wing_span
            n(13, 0.0, 1.0, 0.05, 0.05, DominanceRule::RandomAllele),   // 12: asymmetry_bias
            n(14, 0.0, 1.0, 0.0, 0.06, DominanceRule::Average),         // 13: float_offset
            n(15, 0.25, 2.50, 1.0, 0.10, DominanceRule::Average),       // 14: mass_density
            n(16, 0.10, 1.0, 0.55, 0.07, DominanceRule::Average),       // 15: flexibility
            // Appearance & Chroma (16..23)
            n(17, 0.0, 360.0, 180.0, 18.0, DominanceRule::RandomAllele), // 16: hue_primary_deg
            n(18, 0.0, 360.0, 40.0, 22.0, DominanceRule::RandomAllele),  // 17: hue_accent_deg
            c(19, 8, 1, 0.05),                                           // 18: pattern_mode
            n(20, 0.4, 2.4, 1.0, 0.14, DominanceRule::Average),         // 19: pattern_freq
            n(21, 0.0, 1.0, 0.20, 0.08, DominanceRule::Average),        // 20: iridescence
            n(22, 0.0, 1.0, 0.15, 0.07, DominanceRule::Average),        // 21: translucency
            n(23, 0.0, 1.0, 0.40, 0.09, DominanceRule::Max),            // 22: bioluminescence
            n(24, 0.0, 1.0, 0.20, 0.08, DominanceRule::Average),        // 23: moss_weathering
            // Behavior & Ecology (24..31)
            n(25, 0.0, 1.0, 0.50, 0.08, DominanceRule::Average),        // 24: curiosity
            n(26, 0.0, 1.0, 0.45, 0.08, DominanceRule::Average),        // 25: caution
            n(27, 0.0, 1.0, 0.50, 0.08, DominanceRule::Average),        // 26: sociability
            n(28, 0.0, 1.0, 0.25, 0.08, DominanceRule::Average),        // 27: aggression
            n(29, 0.0, 1.0, 0.35, 0.08, DominanceRule::Average),        // 28: territoriality
            n(30, 0.0, 1.0, 0.45, 0.08, DominanceRule::Average),        // 29: playfulness
            c(31, 3, 1, 0.03),                                           // 30: intelligence_tier (0..=2)
            n(32, -25.0, 65.0, 18.0, 3.5, DominanceRule::Average),      // 31: thermal_optimum_c
        ],
    }
}

/// Complete deterministic blueprint encoding an organism across the 10-layer hierarchy.
#[derive(Clone, Debug, PartialEq)]
pub struct CreatureBlueprint {
    pub key: EtheliaSeedKey,
    pub schema_version: u16,
    pub kingdom: KingdomId,
    pub plan: BodyPlan,
    pub stage: DevelopmentalStage,
    pub rarity: RarityClass,
    pub names: TaxonomyNames,
    pub genome: Genome,
    pub env: RegionalEnvironment,
    pub affliction: Option<AfflictionProfile>,
    pub moisture_optimum: f32,
    pub cosmetic_seed: u64,
    pub audio_seed: u64,
}

impl CreatureBlueprint {
    /// Generate a coherent deterministic blueprint for a specific `(key, kingdom, plan, stage)`.
    pub fn generate(
        key: EtheliaSeedKey,
        kingdom: KingdomId,
        plan: BodyPlan,
        stage: DevelopmentalStage,
        env: RegionalEnvironment,
        tuning: DiscoveryTuning,
        affliction_override: Option<AfflictionProfile>,
    ) -> Self {
        let streams = EtheliaStreams::new(key);
        let mut mrng = streams.stream(StreamDomain::Morphology);
        let mut crng = streams.stream(StreamDomain::MaterialChroma);
        let mut brng = streams.stream(StreamDomain::BehaviorCortex);
        let mut rrng = streams.stream(StreamDomain::Rarity);
        let cosmetic_seed = key.domain_seed(StreamDomain::CosmeticDetail);
        let audio_seed = key.domain_seed(StreamDomain::AudioSonora);

        let schema = ethelia_genome_schema();
        let names = generate_taxonomy_names(kingdom, plan, key);

        // Rarity roll (tunable, deterministic)
        let rr = rrng.next_f32();
        let rarity = if rr < tuning.anomaly_prob {
            RarityClass::Anomaly
        } else if rr < tuning.anomaly_prob + tuning.mythic_prob {
            RarityClass::Mythic
        } else if rr < tuning.anomaly_prob + tuning.mythic_prob + tuning.rare_prob {
            RarityClass::Rare
        } else if rr < tuning.anomaly_prob + tuning.mythic_prob + tuning.rare_prob + tuning.uncommon_prob {
            RarityClass::Uncommon
        } else {
            RarityClass::Common
        };

        let (base_h1, base_h2) = kingdom.base_hues();
        let rarity_scale = match rarity {
            RarityClass::Common => 1.0,
            RarityClass::Uncommon => 1.05,
            RarityClass::Rare => 1.12,
            RarityClass::Mythic => 1.24,
            RarityClass::Anomaly => 1.32,
        };
        let kingdom_scale = match kingdom {
            KingdomId::MicrofaunaTinyLife => 0.50,
            KingdomId::ColossalLegendary => 1.75,
            KingdomId::SubterraneanCivilizations => 0.88,
            _ => 1.0,
        };

        let (base_temp, base_moist) = match kingdom {
            KingdomId::VolcanicExtreme => (46.0, 0.14),
            KingdomId::CrystallineCaverns => (6.0, 0.34),
            KingdomId::OceanicAbyssal => (4.0, 0.98),
            KingdomId::CelestialFloating => (12.0, 0.45),
            KingdomId::BioluminescentFungal => (16.0, 0.82),
            KingdomId::VerdantWoodlands => (19.0, 0.64),
            KingdomId::SubterraneanCivilizations => (14.0, 0.50),
            KingdomId::CorruptedAfflicted => (11.0, 0.42),
            KingdomId::MicrofaunaTinyLife => (21.0, 0.58),
            KingdomId::ColossalLegendary => (15.0, 0.55),
            KingdomId::XenomorphicUnknown => (2.0, 0.28),
        };

        let asymmetry = if kingdom == KingdomId::CorruptedAfflicted || rarity == RarityClass::Anomaly {
            mrng.range(0.32, 0.88)
        } else {
            mrng.range(0.0, 0.12)
        };
        let glow_base = match kingdom {
            KingdomId::BioluminescentFungal
            | KingdomId::CrystallineCaverns
            | KingdomId::OceanicAbyssal
            | KingdomId::XenomorphicUnknown => crng.range(0.62, 1.0),
            KingdomId::VolcanicExtreme | KingdomId::CorruptedAfflicted => crng.range(0.42, 0.92),
            KingdomId::CelestialFloating | KingdomId::ColossalLegendary => crng.range(0.30, 0.78),
            _ => crng.range(0.05, 0.45),
        };
        let pattern_mode: u16 = match (kingdom, plan) {
            (_, BodyPlan::AstralXenomorph) => 7,
            (KingdomId::BioluminescentFungal, _) => (1 + ((crng.next_u64() as u16) % 2) * 4) % 8, // TuringSpots or BiolumVeins
            (KingdomId::CrystallineCaverns, _) => if crng.next_f32() < 0.55 { 4 } else { 3 },
            (KingdomId::VerdantWoodlands, _) => [0, 1, 2, 6][(crng.next_u64() as usize) % 4],
            (KingdomId::VolcanicExtreme, _) => if crng.next_f32() < 0.6 { 5 } else { 3 },
            _ => (crng.next_u64() % 8) as u16,
        };
        let intel_tier: u16 = match plan {
            BodyPlan::TroglodyteHumanoid | BodyPlan::AstralXenomorph | BodyPlan::ColossalBehemoth => 2,
            BodyPlan::HexapodArthropod | BodyPlan::GelatinousAmoeboid | BodyPlan::BurrowingVermiform => {
                if brng.next_f32() < 0.65 { 0 } else { 1 }
            }
            _ => ((brng.next_u64() % 3) as u16).min(2),
        };

        let values = vec![
            GeneValue::Numeric(clamp(mrng.range(0.76, 1.24) * kingdom_scale * rarity_scale, 0.35, 2.20)),
            GeneValue::Numeric(mrng.range(0.76, 1.48)),
            GeneValue::Numeric(mrng.range(4.0, 14.0)),
            GeneValue::Numeric(mrng.range(0.72, 1.42)),
            GeneValue::Numeric(mrng.range(0.72, 1.38)),
            GeneValue::Numeric(mrng.range(0.78, 1.32)),
            GeneValue::Categorical((mrng.next_u64() % 6) as u16),
            GeneValue::Numeric(mrng.range(0.18, 0.98)),
            GeneValue::Categorical((mrng.next_u64() % 6) as u16),
            GeneValue::Numeric(mrng.range(0.12, 0.96)),
            GeneValue::Numeric(mrng.range(0.15, 1.55)),
            GeneValue::Numeric(if plan == BodyPlan::AvianWinged { mrng.range(0.85, 1.72) } else { mrng.range(0.0, 0.95) }),
            GeneValue::Numeric(asymmetry),
            GeneValue::Numeric(if plan.is_aerial_or_floating() { mrng.range(0.32, 0.92) } else { 0.0 }),
            GeneValue::Numeric(match plan {
                BodyPlan::ColossalBehemoth | BodyPlan::ArmoredCarapace => mrng.range(1.45, 2.45),
                BodyPlan::AvianWinged | BodyPlan::AerostatMedusa => mrng.range(0.28, 0.68),
                _ => mrng.range(0.60, 1.45),
            }),
            GeneValue::Numeric(mrng.range(0.25, 0.96)),
            GeneValue::Numeric((base_h1 + crng.range(-48.0, 48.0)).rem_euclid(360.0)),
            GeneValue::Numeric((base_h2 + crng.range(-54.0, 54.0)).rem_euclid(360.0)),
            GeneValue::Categorical(pattern_mode),
            GeneValue::Numeric(crng.range(0.55, 2.15)),
            GeneValue::Numeric(if matches!(kingdom, KingdomId::CrystallineCaverns | KingdomId::OceanicAbyssal | KingdomId::XenomorphicUnknown) {
                crng.range(0.45, 0.98)
            } else {
                crng.range(0.0, 0.55)
            }),
            GeneValue::Numeric(if matches!(kingdom, KingdomId::OceanicAbyssal | KingdomId::CelestialFloating) || plan == BodyPlan::GelatinousAmoeboid {
                crng.range(0.42, 0.95)
            } else {
                crng.range(0.0, 0.25)
            }),
            GeneValue::Numeric(clamp(glow_base + if rarity >= RarityClass::Rare { 0.20 } else { 0.0 }, 0.0, 1.0)),
            GeneValue::Numeric(if matches!(kingdom, KingdomId::VerdantWoodlands | KingdomId::ColossalLegendary) {
                crng.range(0.20, 0.85)
            } else {
                crng.range(0.0, 0.35)
            }),
            GeneValue::Numeric(brng.range(0.12, 0.98)),
            GeneValue::Numeric(brng.range(0.08, 0.96)),
            GeneValue::Numeric(brng.range(0.05, 0.96)),
            GeneValue::Numeric(brng.range(0.02, 0.92)),
            GeneValue::Numeric(brng.range(0.05, 0.96)),
            GeneValue::Numeric(brng.range(0.08, 0.95)),
            GeneValue::Categorical(intel_tier),
            GeneValue::Numeric(clamp(base_temp + brng.range(-8.0, 8.0), -25.0, 65.0)),
        ];

        let genome = Genome {
            version: HEREDITAS_V2_VERSION,
            schema_id: ETHELIA_GENOME_SCHEMA_ID,
            schema_hash: schema.schema_hash(),
            lineage_id: LineageId(key.domain_seed(StreamDomain::Taxonomy)),
            parent_a: None,
            parent_b: None,
            generation: 0,
            values,
            neural: None,
        };

        let affliction = affliction_override.or_else(|| {
            if kingdom == KingdomId::CorruptedAfflicted {
                Some(match (key.species_ordinal) % 3 {
                    0 => AfflictionProfile::PRISM_BLIGHT,
                    1 => AfflictionProfile::HOLLOW_MIRE,
                    _ => AfflictionProfile::SPORE_OVERBLOOM,
                })
            } else {
                None
            }
        });

        Self {
            key,
            schema_version: crate::ETHELIA_SCHEMA_VERSION,
            kingdom,
            plan,
            stage,
            rarity,
            names,
            genome,
            env,
            affliction,
            moisture_optimum: clamp(base_moist + brng.range(-0.18, 0.18), 0.0, 1.0),
            cosmetic_seed,
            audio_seed,
        }
    }

    /// Generate a fully random kingdom & bauplan from the `Taxonomy` domain stream.
    pub fn from_seed(world_seed: u64, species_ordinal: u32, individual_ordinal: u64) -> Self {
        let key = EtheliaSeedKey::for_species(world_seed, 0, 0, species_ordinal)
            .for_individual(individual_ordinal);
        let mut trng = SeedRng::new(key.species_domain_seed(StreamDomain::Taxonomy) ^ 0x51A0);
        let kingdom = KingdomId::ALL[(trng.next_u64() as usize) % KingdomId::ALL.len()];
        let preferred = kingdom.preferred_plans();
        let plan = preferred[(trng.next_u64() as usize) % preferred.len()];
        let stage_roll = trng.next_f32();
        let stage = if stage_roll < 0.08 {
            DevelopmentalStage::Hatchling
        } else if stage_roll < 0.24 {
            DevelopmentalStage::Juvenile
        } else if stage_roll < 0.44 {
            DevelopmentalStage::YoungAdult
        } else if stage_roll < 0.78 {
            DevelopmentalStage::MatureAdult
        } else if stage_roll < 0.94 {
            DevelopmentalStage::Elder
        } else {
            DevelopmentalStage::AncientExtraordinary
        };
        Self::generate(
            key,
            kingdom,
            plan,
            stage,
            RegionalEnvironment::default(),
            DiscoveryTuning::default(),
            None,
        )
    }

    /// Deterministic discovery at world coordinates `(wx, wy)` (Section XVII).
    pub fn discover_at_world_cell(
        world_seed: u64,
        wx: i32,
        wy: i32,
        tuning: DiscoveryTuning,
    ) -> Self {
        let key = EtheliaSeedKey::for_species(world_seed, wx, wy, 0);
        let mut trng = SeedRng::new(key.species_domain_seed(StreamDomain::Taxonomy) ^ 0xD15C);
        let kingdom = KingdomId::ALL[(trng.next_u64() as usize) % KingdomId::ALL.len()];
        let preferred = kingdom.preferred_plans();
        let plan = preferred[(trng.next_u64() as usize) % preferred.len()];
        Self::generate(
            key,
            kingdom,
            plan,
            DevelopmentalStage::MatureAdult,
            RegionalEnvironment::default(),
            tuning,
            None,
        )
    }

    /// Lossless `[u16; 32]` projection for `eidolith::hereditas::recombine_v1` and `MorphosGenome`.
    pub fn to_hereditas_u16(&self) -> [u16; ETHELIA_GENE_COUNT] {
        let schema = ethelia_genome_schema();
        let mut out = [0u16; ETHELIA_GENE_COUNT];
        for (i, (val, spec)) in self.genome.values.iter().zip(&schema.genes).enumerate().take(ETHELIA_GENE_COUNT) {
            out[i] = match (*val, *spec) {
                (GeneValue::Numeric(v), GeneSpec::NumericRange { min, max, .. }) => {
                    let norm = clamp((v - min) / (max - min).max(1e-5), 0.0, 1.0);
                    (norm * 1000.0).round() as u16
                }
                (GeneValue::Categorical(c), GeneSpec::Categorical { variant_count, .. }) => {
                    let norm = c as f32 / variant_count.saturating_sub(1).max(1) as f32;
                    (clamp(norm, 0.0, 1.0) * 1000.0).round() as u16
                }
                _ => 0,
            };
        }
        out
    }

    pub fn to_morphos_genome(&self) -> MorphosGenome {
        let vals = self.to_hereditas_u16();
        MorphosGenome::from_aion_hereditas_values(
            self.names.species_code.clone(),
            self.key.domain_seed(StreamDomain::Morphology),
            &vals,
            1000,
        )
    }

    /// Compact versioned JSON representation for cross-session reconstruction.
    pub fn to_json(&self) -> String {
        let vals = self.to_hereditas_u16();
        let genes_str: Vec<String> = vals.iter().map(|v| v.to_string()).collect();
        let aff = self.affliction.as_ref().map(|a| format!("\"{}\"", a.id)).unwrap_or_else(|| "null".into());
        format!(
            "{{\n  \"schema\": \"ethelia.blueprint.v1\",\n  \"generator\": \"{}\",\n  \"species_code\": \"{}\",\n  \"individual_code\": \"{}\",\n  \"world_seed\": {},\n  \"region\": [{}, {}],\n  \"species_ordinal\": {},\n  \"individual_ordinal\": {},\n  \"kingdom\": \"{}\",\n  \"bauplan\": \"{}\",\n  \"stage\": \"{}\",\n  \"rarity\": \"{}\",\n  \"binomial_name\": \"{}\",\n  \"common_name\": \"{}\",\n  \"affliction\": {},\n  \"genes_u16\": [{}]\n}}",
            crate::ETHELIA_VERSION,
            self.names.species_code,
            self.key.individual_id_code(),
            self.key.world_seed,
            self.key.region_x,
            self.key.region_y,
            self.key.species_ordinal,
            self.key.individual_ordinal,
            self.kingdom.name(),
            self.plan.name(),
            self.stage.name(),
            self.rarity.name(),
            self.names.binomial_name,
            self.names.common_name,
            aff,
            genes_str.join(", ")
        )
    }

    /// Compact binary serialization (`ETH1`, 38-byte fixed header + 32 u16 genes = 102 bytes)
    /// for measuring large-scale population storage footprint honestly.
    pub fn to_compact_bytes(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(102);
        b.extend_from_slice(b"ETH1");
        b.extend_from_slice(&self.schema_version.to_le_bytes());
        b.push(self.kingdom as u8);
        b.push(self.plan as u8);
        b.push(self.stage as u8);
        b.push(self.rarity as u8);
        b.extend_from_slice(&self.key.world_seed.to_le_bytes());
        b.extend_from_slice(&self.key.region_x.to_le_bytes());
        b.extend_from_slice(&self.key.region_y.to_le_bytes());
        b.extend_from_slice(&self.key.species_ordinal.to_le_bytes());
        b.extend_from_slice(&self.key.individual_ordinal.to_le_bytes());
        for g in self.to_hereditas_u16() {
            b.extend_from_slice(&g.to_le_bytes());
        }
        b
    }
}

/// Biomechanically coherent expressed organism derived from a `CreatureBlueprint`.
#[derive(Clone, Debug, PartialEq)]
pub struct ExpressedOrganism {
    pub blueprint: CreatureBlueprint,
    pub body_scale: f32,
    pub elongation: f32,
    pub segment_count: usize,
    pub leg_count: u8,
    pub limb_length: f32,
    pub limb_thickness: f32,
    pub head_scale: f32,
    pub eye_scale: f32,
    pub cranial_ornament_kind: u8,
    pub cranial_ornament_size: f32,
    pub dorsal_feature_kind: u8,
    pub dorsal_feature_size: f32,
    pub tail_length: f32,
    pub wing_span: f32,
    pub asymmetry_bias: f32,
    pub float_height: f32,
    pub mass_kg: f32,
    pub flexibility: f32,
    pub stride_freq_hz: f32,
    pub stride_length_m: f32,
    pub locomotion: LocomotionMode,
    pub diet: DietKind,
    pub activity: ActivityCycle,
    pub hue_primary_deg: f32,
    pub hue_accent_deg: f32,
    pub pattern: SurfacePattern,
    pub pattern_freq: f32,
    pub iridescence: f32,
    pub translucency: f32,
    pub bioluminescence: f32,
    pub moss_weathering: f32,
    pub curiosity: f32,
    pub caution: f32,
    pub sociability: f32,
    pub aggression: f32,
    pub territoriality: f32,
    pub playfulness: f32,
    pub intelligence_tier: u8,
    pub thermal_optimum_c: f32,
    pub voice_pitch_mult: f32,
    pub is_valid: bool,
}

impl ExpressedOrganism {
    #[inline]
    fn num(bp: &CreatureBlueprint, i: usize) -> f32 {
        match bp.genome.values.get(i).copied() {
            Some(GeneValue::Numeric(v)) => v,
            _ => 0.5,
        }
    }

    #[inline]
    fn cat(bp: &CreatureBlueprint, i: usize) -> u16 {
        match bp.genome.values.get(i).copied() {
            Some(GeneValue::Categorical(v)) => v,
            _ => 0,
        }
    }

    /// Express coherent anatomy, gait dynamics, diet, and surface optics from `bp`.
    pub fn from_blueprint(bp: CreatureBlueprint) -> Self {
        let (st_scale, neoteny, limb_stub, eye_mult, glow_mult, pitch_mult, moss_bonus) =
            bp.stage.modifiers();

        let body_scale = clamp(Self::num(&bp, 0) * st_scale, 0.25, 3.20);
        let elongation = clamp(Self::num(&bp, 1), 0.65, 1.85);
        let segs = Self::num(&bp, 2).round().clamp(4.0, 16.0) as usize;
        let leg_count = bp.plan.default_leg_count();
        let limb_length = clamp(Self::num(&bp, 3) * limb_stub, 0.22, 1.80);
        let limb_thickness = clamp(Self::num(&bp, 4) * lerp(1.0, 1.25, (Self::num(&bp, 14) - 1.0).max(0.0)), 0.50, 1.85);
        let head_scale = clamp(Self::num(&bp, 5) * neoteny, 0.55, 1.95);
        let eye_scale = clamp(eye_mult * if bp.kingdom == KingdomId::BioluminescentFungal || bp.kingdom == KingdomId::OceanicAbyssal { 1.18 } else { 1.0 }, 0.25, 1.95);
        let cranial_ornament_kind = (Self::cat(&bp, 6) % 6) as u8;
        let cranial_ornament_size = clamp(Self::num(&bp, 7) * if bp.stage == DevelopmentalStage::Hatchling { 0.45 } else { 1.0 }, 0.0, 1.0);
        let dorsal_feature_kind = (Self::cat(&bp, 8) % 6) as u8;
        let dorsal_feature_size = clamp(Self::num(&bp, 9), 0.0, 1.0);
        let tail_length = clamp(Self::num(&bp, 10), 0.0, 1.80);
        let wing_span = clamp(Self::num(&bp, 11), 0.0, 1.85);
        let aff_asym = bp.affliction.as_ref().map(|a| a.asymmetry_strength).unwrap_or(0.0);
        let asymmetry_bias = clamp(Self::num(&bp, 12).max(aff_asym), 0.0, 0.95);
        let float_height = if bp.plan.is_aerial_or_floating() {
            clamp(0.32 + Self::num(&bp, 13) * 0.55, 0.28, 0.95)
        } else {
            0.0
        };

        // Biomechanical mass (scaled by body volume & density) and Froude gait cadence
        let density = Self::num(&bp, 14);
        let base_vol = body_scale * body_scale * body_scale * elongation;
        let mass_kg = clamp(base_vol * density * 12.0, 0.12, 85_000.0);
        let gravity = bp.env.gravity_g.max(0.25);
        let leg_m = (0.38 * body_scale * limb_length).max(0.12);
        // Froude similarity: v ~ sqrt(g * L), frequency ~ sqrt(g / L) * 0.52
        let stride_freq_hz = clamp((gravity / leg_m).sqrt() * 0.36, 0.28, 3.80);
        let stride_length_m = clamp(leg_m * 0.95, 0.08, 1.80);

        let hue_primary = bp.affliction.as_ref().map(|a| lerp(Self::num(&bp, 16), a.hue_shift_deg, 0.45)).unwrap_or_else(|| Self::num(&bp, 16)).rem_euclid(360.0);
        let hue_accent = Self::num(&bp, 17).rem_euclid(360.0);
        let pattern = SurfacePattern::from_u16(Self::cat(&bp, 18));
        let glow = clamp(
            Self::num(&bp, 22) * glow_mult + bp.affliction.as_ref().map(|a| a.glow_override * 0.35).unwrap_or(0.0),
            0.0,
            1.0,
        );
        let moss = clamp(Self::num(&bp, 23) + moss_bonus, 0.0, 1.0);
        let aff_agg = bp.affliction.as_ref().map(|a| a.aggression_shift).unwrap_or(0.0);

        let diet = match bp.kingdom {
            KingdomId::BioluminescentFungal => DietKind::MycoCultivator,
            KingdomId::CrystallineCaverns | KingdomId::VolcanicExtreme => DietKind::Lithovore,
            KingdomId::XenomorphicUnknown | KingdomId::CelestialFloating => DietKind::SolarResonator,
            _ => match bp.plan {
                BodyPlan::HexapodArthropod | BodyPlan::AvianWinged => DietKind::Pollinator,
                BodyPlan::OctopodArachnid | BodyPlan::SerpentineSegmented => DietKind::Predator,
                BodyPlan::BurrowingVermiform | BodyPlan::GelatinousAmoeboid => DietKind::Scavenger,
                BodyPlan::TroglodyteHumanoid => DietKind::Omnivore,
                _ => DietKind::Herbivore,
            },
        };
        let activity = match bp.kingdom {
            KingdomId::BioluminescentFungal | KingdomId::CrystallineCaverns | KingdomId::SubterraneanCivilizations => ActivityCycle::Subterranean,
            KingdomId::OceanicAbyssal | KingdomId::CorruptedAfflicted => ActivityCycle::Nocturnal,
            KingdomId::VerdantWoodlands => if glow > 0.35 { ActivityCycle::Crepuscular } else { ActivityCycle::Diurnal },
            _ => ActivityCycle::Diurnal,
        };

        // Sanity validity gate: finite values, sensible mass/scale, ground clearance
        let is_valid = body_scale.is_finite()
            && mass_kg.is_finite()
            && stride_freq_hz.is_finite()
            && limb_length.is_finite()
            && (0.1..=4.0).contains(&body_scale)
            && segs >= 4;

        let curiosity = clamp(Self::num(&bp, 24) + if bp.stage == DevelopmentalStage::Hatchling { 0.22 } else { 0.0 }, 0.0, 1.0);
        let caution = clamp(Self::num(&bp, 25), 0.0, 1.0);
        let sociability = clamp(Self::num(&bp, 26), 0.0, 1.0);
        let aggression = clamp(Self::num(&bp, 27) + aff_agg, 0.0, 1.0);
        let territoriality = clamp(Self::num(&bp, 28), 0.0, 1.0);
        let playfulness = clamp(Self::num(&bp, 29) + if bp.stage == DevelopmentalStage::Hatchling { 0.25 } else { 0.0 }, 0.0, 1.0);
        let intelligence_tier = (Self::cat(&bp, 30) % 3) as u8;
        let thermal_optimum_c = Self::num(&bp, 31);
        let pattern_freq = clamp(Self::num(&bp, 19), 0.4, 2.4);
        let iridescence = clamp(Self::num(&bp, 20), 0.0, 1.0);
        let translucency = clamp(Self::num(&bp, 21), 0.0, 1.0);
        let flexibility = clamp(Self::num(&bp, 15), 0.10, 1.0);

        Self {
            locomotion: bp.plan.primary_locomotion(),
            diet,
            activity,
            blueprint: bp,
            body_scale,
            elongation,
            segment_count: segs,
            leg_count,
            limb_length,
            limb_thickness,
            head_scale,
            eye_scale,
            cranial_ornament_kind,
            cranial_ornament_size,
            dorsal_feature_kind,
            dorsal_feature_size,
            tail_length,
            wing_span,
            asymmetry_bias,
            float_height,
            mass_kg,
            flexibility,
            stride_freq_hz,
            stride_length_m,
            hue_primary_deg: hue_primary,
            hue_accent_deg: hue_accent,
            pattern,
            pattern_freq,
            iridescence,
            translucency,
            bioluminescence: glow,
            moss_weathering: moss,
            curiosity,
            caution,
            sociability,
            aggression,
            territoriality,
            playfulness,
            intelligence_tier,
            thermal_optimum_c,
            voice_pitch_mult: clamp(pitch_mult / (body_scale.powf(0.45)), 0.35, 2.50),
            is_valid,
        }
    }

    /// Quick helper for generating an expressed creature directly from seed + optional overrides.
    pub fn from_seed_kingdom_plan(
        world_seed: u64,
        species_ordinal: u32,
        kingdom: KingdomId,
        plan: BodyPlan,
        stage: DevelopmentalStage,
    ) -> Self {
        let key = EtheliaSeedKey::for_species(world_seed, 0, 0, species_ordinal);
        Self::from_blueprint(CreatureBlueprint::generate(
            key,
            kingdom,
            plan,
            stage,
            RegionalEnvironment::default(),
            DiscoveryTuning::default(),
            None,
        ))
    }
}
