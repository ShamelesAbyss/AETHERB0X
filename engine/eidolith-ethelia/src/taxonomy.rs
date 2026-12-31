//! Domain-separated deterministic seed streams, 11 fictional kingdoms of life,
//! 16 distinct anatomical bauplans, and procedural phonotactic binomial naming.

use eidolith_prometheus::math::SeedRng;

/// Strictly isolated random domains so modifying cosmetic details or audio never
/// perturbs body structure, skeleton topology, or behavioral tendencies.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[repr(u64)]
pub enum StreamDomain {
    Taxonomy = 0x5441_584F_4E4F_4D59,
    Morphology = 0x4D4F_5250_484F_4C4F,
    Skeleton = 0x534B_454C_4554_4F4E,
    MaterialChroma = 0x4348_524F_4D41_4249,
    BehaviorCortex = 0x434F_5254_4558_4149,
    AudioSonora = 0x534F_4E4F_5241_564F,
    Rarity = 0x5241_5249_5459_4554,
    CosmeticDetail = 0x434F_534D_4554_4943,
}

/// Canonical deterministic identity key for any fictional species or individual.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct EtheliaSeedKey {
    pub world_seed: u64,
    pub region_x: i32,
    pub region_y: i32,
    pub species_ordinal: u32,
    pub individual_ordinal: u64,
    pub schema_version: u16,
}

impl EtheliaSeedKey {
    pub const fn for_species(world_seed: u64, region_x: i32, region_y: i32, species_ordinal: u32) -> Self {
        Self {
            world_seed,
            region_x,
            region_y,
            species_ordinal,
            individual_ordinal: 0,
            schema_version: crate::ETHELIA_SCHEMA_VERSION,
        }
    }

    pub const fn for_individual(self, individual_ordinal: u64) -> Self {
        Self { individual_ordinal, ..self }
    }

    /// Derive a domain-isolated 64-bit seed using explicit wrapping SplitMix64 mixing.
    pub const fn domain_seed(self, domain: StreamDomain) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        h = mix64(h ^ self.world_seed);
        h = mix64(h.wrapping_add((self.region_x as u32 as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)));
        h = mix64(h.wrapping_add((self.region_y as u32 as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9)));
        h = mix64(h.wrapping_add((self.species_ordinal as u64).wrapping_mul(0x94d0_49bb_1331_11eb)));
        h = mix64(h.wrapping_add(self.individual_ordinal.wrapping_mul(0x517c_c1b7_2722_0a95)));
        h = mix64(h.wrapping_add((self.schema_version as u64).wrapping_mul(0x2545_f491_4f6c_dd1d)));
        mix64(h ^ (domain as u64))
    }

    /// Species-level seed independent of `individual_ordinal`.
    pub const fn species_domain_seed(self, domain: StreamDomain) -> u64 {
        Self { individual_ordinal: 0, ..self }.domain_seed(domain)
    }

    pub fn species_id_code(self) -> String {
        let h = self.species_domain_seed(StreamDomain::Taxonomy) as u32;
        format!("ETH-SP-{h:08X}")
    }

    pub fn individual_id_code(self) -> String {
        let h = self.domain_seed(StreamDomain::Taxonomy);
        format!("ETH-IN-{:012X}", h & 0xFFFF_FFFF_FFFF)
    }
}

/// Collection of independent random streams spawned from one `EtheliaSeedKey`.
#[derive(Clone, Copy, Debug)]
pub struct EtheliaStreams {
    key: EtheliaSeedKey,
}

impl EtheliaStreams {
    pub const fn new(key: EtheliaSeedKey) -> Self {
        Self { key }
    }

    pub const fn key(&self) -> EtheliaSeedKey {
        self.key
    }

    pub fn stream(&self, domain: StreamDomain) -> SeedRng {
        SeedRng::new(self.key.domain_seed(domain))
    }

    pub fn species_stream(&self, domain: StreamDomain) -> SeedRng {
        SeedRng::new(self.key.species_domain_seed(domain))
    }
}

#[inline]
pub const fn mix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// The eleven original kingdoms of fictional life in Operation Ethelia.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum KingdomId {
    VerdantWoodlands = 0,
    BioluminescentFungal = 1,
    CrystallineCaverns = 2,
    SubterraneanCivilizations = 3,
    OceanicAbyssal = 4,
    CelestialFloating = 5,
    VolcanicExtreme = 6,
    CorruptedAfflicted = 7,
    MicrofaunaTinyLife = 8,
    ColossalLegendary = 9,
    XenomorphicUnknown = 10,
}

impl KingdomId {
    pub const ALL: [Self; 11] = [
        Self::VerdantWoodlands,
        Self::BioluminescentFungal,
        Self::CrystallineCaverns,
        Self::SubterraneanCivilizations,
        Self::OceanicAbyssal,
        Self::CelestialFloating,
        Self::VolcanicExtreme,
        Self::CorruptedAfflicted,
        Self::MicrofaunaTinyLife,
        Self::ColossalLegendary,
        Self::XenomorphicUnknown,
    ];

    pub const fn from_u8(v: u8) -> Self {
        Self::ALL[(v as usize) % Self::ALL.len()]
    }

    pub const fn try_from_u8(v: u8) -> Option<Self> {
        if (v as usize) < Self::ALL.len() {
            Some(Self::ALL[v as usize])
        } else {
            None
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::VerdantWoodlands => "Verdant Woodlands",
            Self::BioluminescentFungal => "Bioluminescent Fungal",
            Self::CrystallineCaverns => "Crystalline Caverns",
            Self::SubterraneanCivilizations => "Subterranean Civilizations",
            Self::OceanicAbyssal => "Oceanic Abyssal",
            Self::CelestialFloating => "Celestial Floating",
            Self::VolcanicExtreme => "Volcanic Extreme",
            Self::CorruptedAfflicted => "Corrupted Afflicted",
            Self::MicrofaunaTinyLife => "Microfauna Tiny Life",
            Self::ColossalLegendary => "Colossal Legendary",
            Self::XenomorphicUnknown => "Xenomorphic Unknown",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::VerdantWoodlands => "WOODLAND",
            Self::BioluminescentFungal => "FUNGAL",
            Self::CrystallineCaverns => "CRYSTAL",
            Self::SubterraneanCivilizations => "UNDERGRD",
            Self::OceanicAbyssal => "ABYSSAL",
            Self::CelestialFloating => "CELESTIAL",
            Self::VolcanicExtreme => "VOLCANIC",
            Self::CorruptedAfflicted => "AFFLICTED",
            Self::MicrofaunaTinyLife => "MICRO",
            Self::ColossalLegendary => "COLOSSAL",
            Self::XenomorphicUnknown => "UNKNOWN",
        }
    }

    /// Preferred baseline hues `(primary_deg, accent_deg)` for harmonious palettes.
    pub const fn base_hues(self) -> (f32, f32) {
        match self {
            Self::VerdantWoodlands => (124.0, 44.0),
            Self::BioluminescentFungal => (276.0, 174.0),
            Self::CrystallineCaverns => (202.0, 168.0),
            Self::SubterraneanCivilizations => (28.0, 48.0),
            Self::OceanicAbyssal => (212.0, 182.0),
            Self::CelestialFloating => (232.0, 52.0),
            Self::VolcanicExtreme => (14.0, 38.0),
            Self::CorruptedAfflicted => (294.0, 336.0),
            Self::MicrofaunaTinyLife => (88.0, 192.0),
            Self::ColossalLegendary => (164.0, 42.0),
            Self::XenomorphicUnknown => (256.0, 162.0),
        }
    }

    /// Favored anatomical bauplans that belong naturally inside this kingdom.
    pub const fn preferred_plans(self) -> &'static [BodyPlan] {
        match self {
            Self::VerdantWoodlands => &[
                BodyPlan::CervidQuadruped,
                BodyPlan::BotanicalAmbulatory,
                BodyPlan::AvianWinged,
                BodyPlan::HexapodArthropod,
                BodyPlan::ArmoredCarapace,
            ],
            Self::BioluminescentFungal => &[
                BodyPlan::MyceloidBiped,
                BodyPlan::HexapodArthropod,
                BodyPlan::BotanicalAmbulatory,
                BodyPlan::GelatinousAmoeboid,
                BodyPlan::AerostatMedusa,
            ],
            Self::CrystallineCaverns => &[
                BodyPlan::CrystallineConstruct,
                BodyPlan::OctopodArachnid,
                BodyPlan::SerpentineSegmented,
                BodyPlan::BurrowingVermiform,
                BodyPlan::ArmoredCarapace,
            ],
            Self::SubterraneanCivilizations => &[
                BodyPlan::TroglodyteHumanoid,
                BodyPlan::ArmoredCarapace,
                BodyPlan::BurrowingVermiform,
                BodyPlan::MyceloidBiped,
            ],
            Self::OceanicAbyssal => &[
                BodyPlan::AquaticPelagic,
                BodyPlan::AerostatMedusa,
                BodyPlan::SerpentineSegmented,
                BodyPlan::GelatinousAmoeboid,
                BodyPlan::ArmoredCarapace,
            ],
            Self::CelestialFloating => &[
                BodyPlan::AerostatMedusa,
                BodyPlan::AvianWinged,
                BodyPlan::AquaticPelagic,
                BodyPlan::AstralXenomorph,
            ],
            Self::VolcanicExtreme => &[
                BodyPlan::ArmoredCarapace,
                BodyPlan::BurrowingVermiform,
                BodyPlan::SerpentineSegmented,
                BodyPlan::HexapodArthropod,
                BodyPlan::CrystallineConstruct,
            ],
            Self::CorruptedAfflicted => &[
                BodyPlan::AstralXenomorph,
                BodyPlan::BotanicalAmbulatory,
                BodyPlan::OctopodArachnid,
                BodyPlan::MyceloidBiped,
                BodyPlan::GelatinousAmoeboid,
            ],
            Self::MicrofaunaTinyLife => &[
                BodyPlan::HexapodArthropod,
                BodyPlan::OctopodArachnid,
                BodyPlan::GelatinousAmoeboid,
                BodyPlan::MyceloidBiped,
                BodyPlan::AvianWinged,
            ],
            Self::ColossalLegendary => &[
                BodyPlan::ColossalBehemoth,
                BodyPlan::SerpentineSegmented,
                BodyPlan::BotanicalAmbulatory,
                BodyPlan::AerostatMedusa,
            ],
            Self::XenomorphicUnknown => &[
                BodyPlan::AstralXenomorph,
                BodyPlan::CrystallineConstruct,
                BodyPlan::AerostatMedusa,
                BodyPlan::GelatinousAmoeboid,
            ],
        }
    }
}

/// Sixteen radically distinct anatomical body plans (bauplans).
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum BodyPlan {
    MyceloidBiped = 0,
    CervidQuadruped = 1,
    HexapodArthropod = 2,
    OctopodArachnid = 3,
    SerpentineSegmented = 4,
    AvianWinged = 5,
    AerostatMedusa = 6,
    ArmoredCarapace = 7,
    TroglodyteHumanoid = 8,
    AquaticPelagic = 9,
    GelatinousAmoeboid = 10,
    BotanicalAmbulatory = 11,
    CrystallineConstruct = 12,
    BurrowingVermiform = 13,
    ColossalBehemoth = 14,
    AstralXenomorph = 15,
}

impl BodyPlan {
    pub const ALL: [Self; 16] = [
        Self::MyceloidBiped,
        Self::CervidQuadruped,
        Self::HexapodArthropod,
        Self::OctopodArachnid,
        Self::SerpentineSegmented,
        Self::AvianWinged,
        Self::AerostatMedusa,
        Self::ArmoredCarapace,
        Self::TroglodyteHumanoid,
        Self::AquaticPelagic,
        Self::GelatinousAmoeboid,
        Self::BotanicalAmbulatory,
        Self::CrystallineConstruct,
        Self::BurrowingVermiform,
        Self::ColossalBehemoth,
        Self::AstralXenomorph,
    ];

    pub const fn from_u8(v: u8) -> Self {
        Self::ALL[(v as usize) % Self::ALL.len()]
    }

    pub const fn try_from_u8(v: u8) -> Option<Self> {
        if (v as usize) < Self::ALL.len() {
            Some(Self::ALL[v as usize])
        } else {
            None
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::MyceloidBiped => "Myceloid Biped",
            Self::CervidQuadruped => "Cervid Quadruped",
            Self::HexapodArthropod => "Hexapod Arthropod",
            Self::OctopodArachnid => "Octopod Arachnid",
            Self::SerpentineSegmented => "Serpentine Segmented",
            Self::AvianWinged => "Avian Winged",
            Self::AerostatMedusa => "Aerostat Medusa",
            Self::ArmoredCarapace => "Armored Carapace",
            Self::TroglodyteHumanoid => "Troglodyte Humanoid",
            Self::AquaticPelagic => "Aquatic Pelagic",
            Self::GelatinousAmoeboid => "Gelatinous Amoeboid",
            Self::BotanicalAmbulatory => "Botanical Ambulatory",
            Self::CrystallineConstruct => "Crystalline Construct",
            Self::BurrowingVermiform => "Burrowing Vermiform",
            Self::ColossalBehemoth => "Colossal Behemoth",
            Self::AstralXenomorph => "Astral Xenomorph",
        }
    }

    pub const fn short_label(self) -> &'static str {
        match self {
            Self::MyceloidBiped => "MYCELOID",
            Self::CervidQuadruped => "CERVID",
            Self::HexapodArthropod => "HEXAPOD",
            Self::OctopodArachnid => "OCTOPOD",
            Self::SerpentineSegmented => "SERPENT",
            Self::AvianWinged => "AVIAN",
            Self::AerostatMedusa => "MEDUSA",
            Self::ArmoredCarapace => "CARAPACE",
            Self::TroglodyteHumanoid => "TROGLO",
            Self::AquaticPelagic => "PELAGIC",
            Self::GelatinousAmoeboid => "GELATIN",
            Self::BotanicalAmbulatory => "BOTANIC",
            Self::CrystallineConstruct => "CRYSTAL",
            Self::BurrowingVermiform => "BURROW",
            Self::ColossalBehemoth => "BEHEMOTH",
            Self::AstralXenomorph => "XENOMORPH",
        }
    }

    pub const fn default_leg_count(self) -> u8 {
        match self {
            Self::MyceloidBiped | Self::AvianWinged | Self::TroglodyteHumanoid => 2,
            Self::CervidQuadruped
            | Self::ArmoredCarapace
            | Self::BotanicalAmbulatory
            | Self::ColossalBehemoth => 4,
            Self::HexapodArthropod => 6,
            Self::OctopodArachnid => 8,
            Self::SerpentineSegmented
            | Self::AerostatMedusa
            | Self::AquaticPelagic
            | Self::GelatinousAmoeboid
            | Self::CrystallineConstruct
            | Self::BurrowingVermiform
            | Self::AstralXenomorph => 0,
        }
    }

    pub const fn primary_locomotion(self) -> LocomotionMode {
        match self {
            Self::MyceloidBiped | Self::TroglodyteHumanoid | Self::BotanicalAmbulatory => {
                LocomotionMode::BipedWalk
            }
            Self::CervidQuadruped | Self::ArmoredCarapace => LocomotionMode::QuadrupedTrot,
            Self::HexapodArthropod => LocomotionMode::HexapodTripod,
            Self::OctopodArachnid => LocomotionMode::OctopodWave,
            Self::SerpentineSegmented => LocomotionMode::Slither,
            Self::AvianWinged => LocomotionMode::FlyGlide,
            Self::AerostatMedusa => LocomotionMode::FloatPulse,
            Self::AquaticPelagic => LocomotionMode::Swim,
            Self::GelatinousAmoeboid => LocomotionMode::HopBounce,
            Self::CrystallineConstruct => LocomotionMode::MagneticHover,
            Self::BurrowingVermiform => LocomotionMode::Burrow,
            Self::ColossalBehemoth => LocomotionMode::ColossalStride,
            Self::AstralXenomorph => LocomotionMode::GyroResonate,
        }
    }

    pub const fn is_aerial_or_floating(self) -> bool {
        matches!(
            self,
            Self::AvianWinged
                | Self::AerostatMedusa
                | Self::AquaticPelagic
                | Self::CrystallineConstruct
                | Self::AstralXenomorph
        )
    }
}

/// Primary locomotion gait/physics signature coupled to skeletal topology.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Ord, PartialOrd)]
#[repr(u8)]
pub enum LocomotionMode {
    BipedWalk = 0,
    QuadrupedTrot = 1,
    HexapodTripod = 2,
    OctopodWave = 3,
    Slither = 4,
    FlyGlide = 5,
    FloatPulse = 6,
    Swim = 7,
    HopBounce = 8,
    MagneticHover = 9,
    Burrow = 10,
    ColossalStride = 11,
    GyroResonate = 12,
}

impl LocomotionMode {
    pub const ALL: [Self; 13] = [
        Self::BipedWalk,
        Self::QuadrupedTrot,
        Self::HexapodTripod,
        Self::OctopodWave,
        Self::Slither,
        Self::FlyGlide,
        Self::FloatPulse,
        Self::Swim,
        Self::HopBounce,
        Self::MagneticHover,
        Self::Burrow,
        Self::ColossalStride,
        Self::GyroResonate,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::BipedWalk => "Biped Walk",
            Self::QuadrupedTrot => "Quadruped Trot",
            Self::HexapodTripod => "Hexapod Tripod",
            Self::OctopodWave => "Octopod Wave",
            Self::Slither => "Serpentine Slither",
            Self::FlyGlide => "Winged Flight",
            Self::FloatPulse => "Aerostat Jet-Pulse",
            Self::Swim => "Pelagic Swim",
            Self::HopBounce => "Viscoelastic Hop",
            Self::MagneticHover => "Magnetic Hover",
            Self::Burrow => "Peristaltic Burrow",
            Self::ColossalStride => "Colossal Stride",
            Self::GyroResonate => "Gyroscopic Resonance",
        }
    }
}

/// Deterministic phonotactic names for a generated species.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TaxonomyNames {
    pub species_code: String,
    pub genus: String,
    pub epithet: String,
    pub binomial_name: String,
    pub common_name: String,
    pub clade_family: &'static str,
}

pub fn generate_taxonomy_names(
    kingdom: KingdomId,
    plan: BodyPlan,
    key: EtheliaSeedKey,
) -> TaxonomyNames {
    let mut rng = SeedRng::new(key.species_domain_seed(StreamDomain::Taxonomy));
    let genus_root = match plan {
        BodyPlan::MyceloidBiped => &["Mycel", "Spor", "Velut", "Hyph", "Agar", "Capul"][..],
        BodyPlan::CervidQuadruped => &["Cerv", "Sylva", "Antel", "Foli", "Brach", "Verd"][..],
        BodyPlan::HexapodArthropod => &["Chit", "Elytr", "Scarab", "Mell", "Tars", "Glint"][..],
        BodyPlan::OctopodArachnid => &["Arach", "Silic", "Vexel", "Telum", "Octav", "Crisp"][..],
        BodyPlan::SerpentineSegmented => &["Ophid", "Sinu", "Naut", "Serp", "Viper", "Helix"][..],
        BodyPlan::AvianWinged => &["Ala", "Plum", "Zeph", "Vesper", "Aeth", "Pinn"][..],
        BodyPlan::AerostatMedusa => &["Medus", "Nimb", "Pelag", "Velum", "Aeros", "Cael"][..],
        BodyPlan::ArmoredCarapace => &["Testu", "Basa", "Lorica", "Scut", "Obsid", "Thal"][..],
        BodyPlan::TroglodyteHumanoid => &["Trog", "Speleo", "Lant", "Khor", "Delv", "Sott"][..],
        BodyPlan::AquaticPelagic => &["Abyss", "Mant", "Bath", "Esca", "Corall", "Unda"][..],
        BodyPlan::GelatinousAmoeboid => &["Vitr", "Gluco", "Pellu", "Blob", "Lumen", "Amoe"][..],
        BodyPlan::BotanicalAmbulatory => &["Dendr", "Briar", "Flor", "Rhiz", "Lich", "Kerm"][..],
        BodyPlan::CrystallineConstruct => &["Prism", "Quarz", "Facet", "Beryl", "Geod", "Selen"][..],
        BodyPlan::BurrowingVermiform => &["Foss", "Tereb", "Verm", "Silt", "Calx", "Borer"][..],
        BodyPlan::ColossalBehemoth => &["Titan", "Monol", "Orbis", "Behem", "Calde", "Vasta"][..],
        BodyPlan::AstralXenomorph => &["Xenot", "Chlad", "Ophan", "Toron", "Astru", "Orph"][..],
    };
    let genus_suffix = ["ith", "ora", "us", "ix", "on", "ia", "an", "um"];
    let epithets = match kingdom {
        KingdomId::VerdantWoodlands => &["sylvestris", "florida", "muscosa", "vernalis", "umbrata", "viridis"][..],
        KingdomId::BioluminescentFungal => &["lucens", "stellata", "noctua", "sporata", "cyanea", "velata"][..],
        KingdomId::CrystallineCaverns => &["crystallina", "vitrea", "resonans", "prismata", "fulgens", "dura"][..],
        KingdomId::SubterraneanCivilizations => &["fabrica", "lucerna", "civica", "profunda", "caverna", "artifex"][..],
        KingdomId::OceanicAbyssal => &["abyssalis", "pelagica", "corallia", "caerulea", "profunda", "undina"][..],
        KingdomId::CelestialFloating => &["caelestis", "nimbosa", "solaris", "aetheria", "volans", "cirra"][..],
        KingdomId::VolcanicExtreme => &["ignea", "basaltica", "cineris", "caldera", "obsidian", "fervida"][..],
        KingdomId::CorruptedAfflicted => &["fracta", "vacua", "distorta", "prismalis", "asymm", "obliqua"][..],
        KingdomId::MicrofaunaTinyLife => &["minima", "pygmaea", "parvula", "saltans", "tenera", "levis"][..],
        KingdomId::ColossalLegendary => &["gigantea", "antiqua", "montana", "aeterna", "vasta", "regalis"][..],
        KingdomId::XenomorphicUnknown => &["harmonica", "chladni", "gyro", "paradoxa", "ignota", "symphonia"][..],
    };
    let adj = match kingdom {
        KingdomId::VerdantWoodlands => &["Moss", "Petal", "Fern", "Dawn", "Dew", "Briar"][..],
        KingdomId::BioluminescentFungal => &["Glow", "Spore", "Mist", "Velvet", "Loom", "Shiver"][..],
        KingdomId::CrystallineCaverns => &["Prism", "Chime", "Shard", "Quartz", "Opal", "Echo"][..],
        KingdomId::SubterraneanCivilizations => &["Lantern", "Delver", "Tinker", "Vault", "Hearth", "Cairn"][..],
        KingdomId::OceanicAbyssal => &["Tide", "Pearl", "Coral", "Drift", "Brine", "Abyss"][..],
        KingdomId::CelestialFloating => &["Cloud", "Sun", "Zephyr", "Halo", "Drift", "Sky"][..],
        KingdomId::VolcanicExtreme => &["Ember", "Basalt", "Cinder", "Magma", "Glass", "Pyre"][..],
        KingdomId::CorruptedAfflicted => &["Hollow", "Split", "Blight", "Warped", "Vein", "Rift"][..],
        KingdomId::MicrofaunaTinyLife => &["Pip", "Speck", "Mite", "Twig", "Thimble", "Dust"][..],
        KingdomId::ColossalLegendary => &["Ridge", "Elder", "World", "Peak", "Vault", "Atlas"][..],
        KingdomId::XenomorphicUnknown => &["Chord", "Torus", "Wave", "Node", "Ophic", "Pulse"][..],
    };
    let noun = match plan {
        BodyPlan::MyceloidBiped => &["Cap", "Mycelith", "Puff", "Morel", "Lantern"][..],
        BodyPlan::CervidQuadruped => &["Stag", "Fawn", "Antler", "Strider", "Grazer"][..],
        BodyPlan::HexapodArthropod => &["Beetle", "Skitter", "Moth", "Cicada", "Weevil"][..],
        BodyPlan::OctopodArachnid => &["Weaver", "Spinner", "Scuttle", "Loom", "Strider"][..],
        BodyPlan::SerpentineSegmented => &["Wyrm", "Ribbon", "Coil", "Serpent", "Eel"][..],
        BodyPlan::AvianWinged => &["Glider", "Wren", "Swift", "Heron", "Moth"][..],
        BodyPlan::AerostatMedusa => &["Bell", "Jelly", "Float", "Drifter", "Balloon"][..],
        BodyPlan::ArmoredCarapace => &["Shell", "Turtle", "Crag", "Roller", "Beetle"][..],
        BodyPlan::TroglodyteHumanoid => &["Gnome", "Mason", "Scout", "Keeper", "Warden"][..],
        BodyPlan::AquaticPelagic => &["Manta", "Ray", "Swimmer", "Fin", "Lure"][..],
        BodyPlan::GelatinousAmoeboid => &["Drop", "Slime", "Jelly", "Glob", "Orb"][..],
        BodyPlan::BotanicalAmbulatory => &["Treant", "Sprout", "Shrub", "Root", "Bloom"][..],
        BodyPlan::CrystallineConstruct => &["Prism", "Golem", "Cluster", "Geode", "Spire"][..],
        BodyPlan::BurrowingVermiform => &["Auger", "Mole", "Worm", "Digger", "Drill"][..],
        BodyPlan::ColossalBehemoth => &["Titan", "Walker", "Isle", "Maw", "Colossus"][..],
        BodyPlan::AstralXenomorph => &["Resonator", "Gyro", "Harp", "Loom", "Poly"][..],
    };

    let g_root = genus_root[(rng.next_u64() as usize) % genus_root.len()];
    let g_suf = genus_suffix[(rng.next_u64() as usize) % genus_suffix.len()];
    let genus = format!("{g_root}{g_suf}");
    let epithet = epithets[(rng.next_u64() as usize) % epithets.len()].to_string();
    let binomial_name = format!("{genus} {epithet}");
    let a = adj[(rng.next_u64() as usize) % adj.len()];
    let n = noun[(rng.next_u64() as usize) % noun.len()];
    let common_name = format!("{a} {n}");

    TaxonomyNames {
        species_code: key.species_id_code(),
        genus,
        epithet,
        binomial_name,
        common_name,
        clade_family: plan.name(),
    }
}
