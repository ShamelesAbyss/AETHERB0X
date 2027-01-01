// SPDX-License-Identifier: Apache-2.0
//! Small seed-bounded native art atlas. Original source recipes, no packaged images.
//! PROMETHEUS supplies material pigment, plant geometry and orthographic baking;
//! ETHELIA supplies live bauplans, gait posing and shared species palette variants.
use crate::bestiary::{generate_procedural_specimen, Kind};
use crate::exotics::Recipe;
use eidolith::entropy::{EntropyCell, EntropyMaterial};
use eidolith_ethelia::{
    anatomy::build_organism_sdf,
    blueprint::{DevelopmentalStage, ExpressedOrganism},
    chroma_bio::{bake_creature_ortho, generate_bio_palette},
    foundry::SharedSpeciesTemplate,
    locomotion::{evaluate_creature_pose, CreatureClip},
};
use eidolith_prometheus::{
    flora::{generate_tree, FloraEnv, TreeSpecies},
    iconograph::{bake_ortho, pack_atlas, AtlasFrame, BakeConfig, PaletteKind},
    math::Vec3,
    morphos::{sd_capsule, sd_ellipsoid, sd_round_box, SdfHit, SdfScene},
    png::ImageRgba,
};

pub const INNER: usize = 32;
pub const GUTTER: usize = 2;
const CORE_COLUMNS: usize = 6;
const COLUMNS: usize = CORE_COLUMNS + 1;
const ROWS: usize = (StudioFrame::ALL.len() + COLUMNS - 1) / COLUMNS;
const CELL: usize = INNER + 2 * GUTTER;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub enum StudioFrame {
    DeepWater,
    Shallows,
    Sand,
    Meadow,
    Woodland,
    Stone,
    Snow,
    Lava,
    Ash,
    Oak,
    Spire,
    Willow,
    Mycelium,
    Grazer,
    GrazerWalk,
    Skimmer,
    SkimmerSwim,
    Mycelite,
    MyceliteWalk,
    Hut,
    Hall,
    Fort,
    Human,
    Dwarf,
    Elf,
    Orc,
    CrystalGrazer,
    CrystalHover,
    AetherDrift,
    AetherPulse,
    GloomStalker,
    GloomScuttle,
    Boat,
    Cindercoil,
    Flintskitter,
    CalamityGlint,
    CanopySkimmer,
    CanopySkimmerWingbeat,
    MireJelly,
    MireJellyPulse,
    QuartzSerpent,
    QuartzSerpentSlither,
    AbyssLantern,
    AbyssLanternPulse,
    CinderShell,
    CinderShellStride,
    Suncrest,
    SuncrestWingbeat,
    HumanStep,
    DwarfStep,
    ElfStep,
    OrcStep,
    CrystalCrown,
    CrystalCrownMove,
    CrystalBlade,
    CrystalBladeMove,
    DriftCrown,
    DriftCrownMove,
    DriftVeil,
    DriftVeilMove,
    GloomBramble,
    GloomBrambleMove,
    GloomRazor,
    GloomRazorMove,
    StagIdleA,
    StagIdleB,
    StagWalkA,
    StagWalkB,
    StagYoungIdleA,
    StagYoungIdleB,
    StagYoungWalkA,
    StagYoungWalkB,
    ShoalIdleA,
    ShoalIdleB,
    ShoalSwimA,
    ShoalSwimB,
    ShoalYoungIdleA,
    ShoalYoungIdleB,
    ShoalYoungSwimA,
    ShoalYoungSwimB,
    CrystalAdultIdleA,
    CrystalAdultIdleB,
    CrystalAdultWalkA,
    CrystalAdultWalkB,
    CrystalYoungIdleA,
    CrystalYoungIdleB,
    CrystalYoungWalkA,
    CrystalYoungWalkB,
    CinderAdultIdleA,
    CinderAdultIdleB,
    CinderAdultStrideA,
    CinderAdultStrideB,
    CinderElderIdleA,
    CinderElderIdleB,
    CinderElderStrideA,
    CinderElderStrideB,
    // Append only. Existing atlas cells keep their pixel coordinates.
    DawnHall,
    DawnCottage,
    DawnLoft,
    DawnLodge,
    SlateHall,
    SlateCottage,
    SlateLoft,
    SlateLodge,
    LeafHall,
    LeafCottage,
    LeafLoft,
    LeafLodge,
    EmberHall,
    EmberCottage,
    EmberLoft,
    EmberLodge,
    LanternHall,
    LanternCottage,
    LanternLoft,
    LanternLodge,
    StonePad,
    TimberFrame,
    RoofFrame,
    Ruin,
    Citadel,
    DawnCitizen,
    DawnStride,
    SlateCitizen,
    SlateStride,
    LeafCitizen,
    LeafStride,
    EmberCitizen,
    EmberStride,
    LanternCitizen,
    LanternStride,
    Clinker,
    TimberWagon,
    StoneWagon,
    Furrows,
    Sprouts,
    Barley,
    Wilt,
    Crown,
    Cedar,
    Cherry,
    CopperBeech,
    Osier,
    Cypress,
    Pike,
    Lane1,
    Lane2,
    Lane3,
    Lane4,
    Lane5,
    Lane6,
    Lane7,
    Lane8,
    Lane9,
    Lane10,
    Lane11,
    Lane12,
    Lane13,
    Lane14,
    Lane15,
    SunStar,
    Puff,
    Crag,
    Standard,
    Tuft,
    Bloom,
    DuneGrass,
    Ripple,
    Bank1,
    Bank2,
    Bank3,
    Bank4,
    Bank5,
    Bank6,
    Bank7,
    Bank8,
    Bank9,
    Bank10,
    Bank11,
    Bank12,
    Bank13,
    Bank14,
    Bank15,
    FoamCorner,
    CurrentEast,
    CurrentSouth,
    SwellA,
    SwellB,
    Summit,
    Glacier,
    Scree,
    Timberline,
    OldOak,
    FirGroup,
    Mangrove,
    RedMaple,
}

const NAMES: &[&str] = &[
    "deep_water",
    "shallows",
    "sand",
    "meadow",
    "woodland",
    "stone",
    "snow",
    "lava",
    "ash",
    "oak",
    "spire",
    "willow",
    "mycelium",
    "grazer",
    "grazer_walk",
    "skimmer",
    "skimmer_swim",
    "mycelite",
    "mycelite_walk",
    "hut",
    "hall",
    "fort",
    "human",
    "dwarf",
    "elf",
    "orc",
    "crystal_grazer",
    "crystal_hover",
    "aether_drift",
    "aether_pulse",
    "gloom_stalker",
    "gloom_scuttle",
    "boat",
    "cindercoil",
    "flintskitter",
    "calamity_glint",
    "canopy_skimmer",
    "canopy_skimmer_wingbeat",
    "mire_jelly",
    "mire_jelly_pulse",
    "quartz_serpent",
    "quartz_serpent_slither",
    "abyss_lantern",
    "abyss_lantern_pulse",
    "cinder_shell",
    "cinder_shell_stride",
    "suncrest",
    "suncrest_wingbeat",
    "human_step",
    "dwarf_step",
    "elf_step",
    "orc_step",
    "crystal_crown",
    "crystal_crown_move",
    "crystal_blade",
    "crystal_blade_move",
    "drift_crown",
    "drift_crown_move",
    "drift_veil",
    "drift_veil_move",
    "gloom_bramble",
    "gloom_bramble_move",
    "gloom_razor",
    "gloom_razor_move",
    "stag_idle_a",
    "stag_idle_b",
    "stag_walk_a",
    "stag_walk_b",
    "stag_young_idle_a",
    "stag_young_idle_b",
    "stag_young_walk_a",
    "stag_young_walk_b",
    "shoal_idle_a",
    "shoal_idle_b",
    "shoal_swim_a",
    "shoal_swim_b",
    "shoal_young_idle_a",
    "shoal_young_idle_b",
    "shoal_young_swim_a",
    "shoal_young_swim_b",
    "crystal_adult_idle_a",
    "crystal_adult_idle_b",
    "crystal_adult_walk_a",
    "crystal_adult_walk_b",
    "crystal_young_idle_a",
    "crystal_young_idle_b",
    "crystal_young_walk_a",
    "crystal_young_walk_b",
    "cinder_adult_idle_a",
    "cinder_adult_idle_b",
    "cinder_adult_stride_a",
    "cinder_adult_stride_b",
    "cinder_elder_idle_a",
    "cinder_elder_idle_b",
    "cinder_elder_stride_a",
    "cinder_elder_stride_b",
    "dawn_hall",
    "dawn_cottage",
    "dawn_loft",
    "dawn_lodge",
    "slate_hall",
    "slate_cottage",
    "slate_loft",
    "slate_lodge",
    "leaf_hall",
    "leaf_cottage",
    "leaf_loft",
    "leaf_lodge",
    "ember_hall",
    "ember_cottage",
    "ember_loft",
    "ember_lodge",
    "lantern_hall",
    "lantern_cottage",
    "lantern_loft",
    "lantern_lodge",
    "stone_pad",
    "timber_frame",
    "roof_frame",
    "ruin",
    "citadel",
    "dawn_citizen",
    "dawn_stride",
    "slate_citizen",
    "slate_stride",
    "leaf_citizen",
    "leaf_stride",
    "ember_citizen",
    "ember_stride",
    "lantern_citizen",
    "lantern_stride",
    "clinker",
    "timber_wagon",
    "stone_wagon",
    "furrows",
    "sprouts",
    "barley",
    "wilt",
    "crown",
    "cedar",
    "cherry",
    "copper_beech",
    "osier",
    "cypress",
    "pike",
    "lane1",
    "lane2",
    "lane3",
    "lane4",
    "lane5",
    "lane6",
    "lane7",
    "lane8",
    "lane9",
    "lane10",
    "lane11",
    "lane12",
    "lane13",
    "lane14",
    "lane15",
    "sun_star",
    "puff",
    "crag",
    "standard",
    "tuft",
    "bloom",
    "dune_grass",
    "ripple",
    "bank1",
    "bank2",
    "bank3",
    "bank4",
    "bank5",
    "bank6",
    "bank7",
    "bank8",
    "bank9",
    "bank10",
    "bank11",
    "bank12",
    "bank13",
    "bank14",
    "bank15",
    "foam_corner",
    "current_east",
    "current_south",
    "swell_a",
    "swell_b",
    "summit",
    "glacier",
    "scree",
    "timberline",
    "old_oak",
    "fir_group",
    "mangrove",
    "red_maple",
];

/// Four-frame procedural animation set (2 idle + 2 locomotion frames) sharing one
/// baked camera and ground pivot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LivingFrames {
    pub idle_a: StudioFrame,
    pub idle_b: StudioFrame,
    pub move_a: StudioFrame,
    pub move_b: StudioFrame,
}

impl StudioFrame {
    pub const ALL: [Self; 196] = [
        Self::DeepWater,
        Self::Shallows,
        Self::Sand,
        Self::Meadow,
        Self::Woodland,
        Self::Stone,
        Self::Snow,
        Self::Lava,
        Self::Ash,
        Self::Oak,
        Self::Spire,
        Self::Willow,
        Self::Mycelium,
        Self::Grazer,
        Self::GrazerWalk,
        Self::Skimmer,
        Self::SkimmerSwim,
        Self::Mycelite,
        Self::MyceliteWalk,
        Self::Hut,
        Self::Hall,
        Self::Fort,
        Self::Human,
        Self::Dwarf,
        Self::Elf,
        Self::Orc,
        Self::CrystalGrazer,
        Self::CrystalHover,
        Self::AetherDrift,
        Self::AetherPulse,
        Self::GloomStalker,
        Self::GloomScuttle,
        Self::Boat,
        Self::Cindercoil,
        Self::Flintskitter,
        Self::CalamityGlint,
        Self::CanopySkimmer,
        Self::CanopySkimmerWingbeat,
        Self::MireJelly,
        Self::MireJellyPulse,
        Self::QuartzSerpent,
        Self::QuartzSerpentSlither,
        Self::AbyssLantern,
        Self::AbyssLanternPulse,
        Self::CinderShell,
        Self::CinderShellStride,
        Self::Suncrest,
        Self::SuncrestWingbeat,
        Self::HumanStep,
        Self::DwarfStep,
        Self::ElfStep,
        Self::OrcStep,
        Self::CrystalCrown,
        Self::CrystalCrownMove,
        Self::CrystalBlade,
        Self::CrystalBladeMove,
        Self::DriftCrown,
        Self::DriftCrownMove,
        Self::DriftVeil,
        Self::DriftVeilMove,
        Self::GloomBramble,
        Self::GloomBrambleMove,
        Self::GloomRazor,
        Self::GloomRazorMove,
        Self::StagIdleA,
        Self::StagIdleB,
        Self::StagWalkA,
        Self::StagWalkB,
        Self::StagYoungIdleA,
        Self::StagYoungIdleB,
        Self::StagYoungWalkA,
        Self::StagYoungWalkB,
        Self::ShoalIdleA,
        Self::ShoalIdleB,
        Self::ShoalSwimA,
        Self::ShoalSwimB,
        Self::ShoalYoungIdleA,
        Self::ShoalYoungIdleB,
        Self::ShoalYoungSwimA,
        Self::ShoalYoungSwimB,
        Self::CrystalAdultIdleA,
        Self::CrystalAdultIdleB,
        Self::CrystalAdultWalkA,
        Self::CrystalAdultWalkB,
        Self::CrystalYoungIdleA,
        Self::CrystalYoungIdleB,
        Self::CrystalYoungWalkA,
        Self::CrystalYoungWalkB,
        Self::CinderAdultIdleA,
        Self::CinderAdultIdleB,
        Self::CinderAdultStrideA,
        Self::CinderAdultStrideB,
        Self::CinderElderIdleA,
        Self::CinderElderIdleB,
        Self::CinderElderStrideA,
        Self::CinderElderStrideB,
        Self::DawnHall,
        Self::DawnCottage,
        Self::DawnLoft,
        Self::DawnLodge,
        Self::SlateHall,
        Self::SlateCottage,
        Self::SlateLoft,
        Self::SlateLodge,
        Self::LeafHall,
        Self::LeafCottage,
        Self::LeafLoft,
        Self::LeafLodge,
        Self::EmberHall,
        Self::EmberCottage,
        Self::EmberLoft,
        Self::EmberLodge,
        Self::LanternHall,
        Self::LanternCottage,
        Self::LanternLoft,
        Self::LanternLodge,
        Self::StonePad,
        Self::TimberFrame,
        Self::RoofFrame,
        Self::Ruin,
        Self::Citadel,
        Self::DawnCitizen,
        Self::DawnStride,
        Self::SlateCitizen,
        Self::SlateStride,
        Self::LeafCitizen,
        Self::LeafStride,
        Self::EmberCitizen,
        Self::EmberStride,
        Self::LanternCitizen,
        Self::LanternStride,
        Self::Clinker,
        Self::TimberWagon,
        Self::StoneWagon,
        Self::Furrows,
        Self::Sprouts,
        Self::Barley,
        Self::Wilt,
        Self::Crown,
        Self::Cedar,
        Self::Cherry,
        Self::CopperBeech,
        Self::Osier,
        Self::Cypress,
        Self::Pike,
        Self::Lane1,
        Self::Lane2,
        Self::Lane3,
        Self::Lane4,
        Self::Lane5,
        Self::Lane6,
        Self::Lane7,
        Self::Lane8,
        Self::Lane9,
        Self::Lane10,
        Self::Lane11,
        Self::Lane12,
        Self::Lane13,
        Self::Lane14,
        Self::Lane15,
        Self::SunStar,
        Self::Puff,
        Self::Crag,
        Self::Standard,
        Self::Tuft,
        Self::Bloom,
        Self::DuneGrass,
        Self::Ripple,
        Self::Bank1,
        Self::Bank2,
        Self::Bank3,
        Self::Bank4,
        Self::Bank5,
        Self::Bank6,
        Self::Bank7,
        Self::Bank8,
        Self::Bank9,
        Self::Bank10,
        Self::Bank11,
        Self::Bank12,
        Self::Bank13,
        Self::Bank14,
        Self::Bank15,
        Self::FoamCorner,
        Self::CurrentEast,
        Self::CurrentSouth,
        Self::SwellA,
        Self::SwellB,
        Self::Summit,
        Self::Glacier,
        Self::Scree,
        Self::Timberline,
        Self::OldOak,
        Self::FirGroup,
        Self::Mangrove,
        Self::RedMaple,
    ];

    pub(crate) fn edge_to_edge(self)->bool{
        (Self::Lane1 as usize..=Self::Lane15 as usize).contains(&(self as usize))
            || (Self::Bank1 as usize..=Self::FoamCorner as usize).contains(&(self as usize))
    }

    /// A fixed-camera passing/contact pose paired to the existing rest sprite.
    /// Callers select motion only for a real live worker move.
    pub const fn citizen_motion(self) -> Option<Self> {
        match self {
            Self::Human => Some(Self::HumanStep),
            Self::Dwarf => Some(Self::DwarfStep),
            Self::Elf => Some(Self::ElfStep),
            Self::Orc => Some(Self::OrcStep),
            Self::Mycelite => Some(Self::MyceliteWalk),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        NAMES[self as usize]
    }

    /// Match the authoritative bestiary species with its stable idle and motion taps.
    /// Use an immutable native lineage to select a close phenotype. These
    /// are original anatomical exemplars, not exact per-individual meshes.
    pub fn detailed_bestiary(kind: Kind, lineage: u64) -> Option<(Self, Self)> {
        let h = lineage.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        let alternate = (h ^ h.rotate_right(29)) >> 63 != 0;
        Some(match (kind, alternate) {
            (Kind::CrystalGrazer, false) => (Self::CrystalCrown, Self::CrystalCrownMove),
            (Kind::CrystalGrazer, true) => (Self::CrystalBlade, Self::CrystalBladeMove),
            (Kind::AetherDrift, false) => (Self::DriftCrown, Self::DriftCrownMove),
            (Kind::AetherDrift, true) => (Self::DriftVeil, Self::DriftVeilMove),
            (Kind::GloomStalker, false) => (Self::GloomBramble, Self::GloomBrambleMove),
            (Kind::GloomStalker, true) => (Self::GloomRazor, Self::GloomRazorMove),
            _ => return None,
        })
    }

    pub fn bestiary(kind: Kind) -> (Self, Self) {
        match kind {
            Kind::VerdantStag => (Self::Grazer, Self::GrazerWalk),
            Kind::LanternMycelith => (Self::Mycelite, Self::MyceliteWalk),
            Kind::AbyssShoal => (Self::Skimmer, Self::SkimmerSwim),
            Kind::CrystalGrazer => (Self::CrystalGrazer, Self::CrystalHover),
            Kind::AetherDrift => (Self::AetherDrift, Self::AetherPulse),
            Kind::GloomStalker => (Self::GloomStalker, Self::GloomScuttle),
        }
    }

    pub fn living_bestiary(kind: Kind, stage: DevelopmentalStage) -> Option<LivingFrames> {
        let young = matches!(
            stage,
            DevelopmentalStage::Dormant
                | DevelopmentalStage::Hatchling
                | DevelopmentalStage::Juvenile
                | DevelopmentalStage::YoungAdult
        );
        Some(match (kind, young) {
            (Kind::VerdantStag, false) => LivingFrames {
                idle_a: Self::StagIdleA,
                idle_b: Self::StagIdleB,
                move_a: Self::StagWalkA,
                move_b: Self::StagWalkB,
            },
            (Kind::VerdantStag, true) => LivingFrames {
                idle_a: Self::StagYoungIdleA,
                idle_b: Self::StagYoungIdleB,
                move_a: Self::StagYoungWalkA,
                move_b: Self::StagYoungWalkB,
            },
            (Kind::AbyssShoal, false) => LivingFrames {
                idle_a: Self::ShoalIdleA,
                idle_b: Self::ShoalIdleB,
                move_a: Self::ShoalSwimA,
                move_b: Self::ShoalSwimB,
            },
            (Kind::AbyssShoal, true) => LivingFrames {
                idle_a: Self::ShoalYoungIdleA,
                idle_b: Self::ShoalYoungIdleB,
                move_a: Self::ShoalYoungSwimA,
                move_b: Self::ShoalYoungSwimB,
            },
            (Kind::CrystalGrazer, false) => LivingFrames {
                idle_a: Self::CrystalAdultIdleA,
                idle_b: Self::CrystalAdultIdleB,
                move_a: Self::CrystalAdultWalkA,
                move_b: Self::CrystalAdultWalkB,
            },
            (Kind::CrystalGrazer, true) => LivingFrames {
                idle_a: Self::CrystalYoungIdleA,
                idle_b: Self::CrystalYoungIdleB,
                move_a: Self::CrystalYoungWalkA,
                move_b: Self::CrystalYoungWalkB,
            },
            _ => return None,
        })
    }

    pub fn living_exotic(recipe: Recipe, stage: DevelopmentalStage) -> Option<LivingFrames> {
        let elder = matches!(
            stage,
            DevelopmentalStage::Elder | DevelopmentalStage::AncientExtraordinary
        );
        match (recipe, elder) {
            (Recipe::CinderShell, false) => Some(LivingFrames {
                idle_a: Self::CinderAdultIdleA,
                idle_b: Self::CinderAdultIdleB,
                move_a: Self::CinderAdultStrideA,
                move_b: Self::CinderAdultStrideB,
            }),
            (Recipe::CinderShell, true) => Some(LivingFrames {
                idle_a: Self::CinderElderIdleA,
                idle_b: Self::CinderElderIdleB,
                move_a: Self::CinderElderStrideA,
                move_b: Self::CinderElderStrideB,
            }),
            _ => None,
        }
    }

    /// Stable representative poses of the actual recipe, not individual live genomes.
    pub const fn exotic(recipe: Recipe) -> (Self, Self) {
        match recipe {
            Recipe::CanopySkimmer => (Self::CanopySkimmer, Self::CanopySkimmerWingbeat),
            Recipe::MireJelly => (Self::MireJelly, Self::MireJellyPulse),
            Recipe::QuartzSerpent => (Self::QuartzSerpent, Self::QuartzSerpentSlither),
            Recipe::AbyssLantern => (Self::AbyssLantern, Self::AbyssLanternPulse),
            Recipe::CinderShell => (Self::CinderShell, Self::CinderShellStride),
            Recipe::Suncrest => (Self::Suncrest, Self::SuncrestWingbeat),
        }
    }

    /// Surface appearance follows the current terrain cell, never the seed alone.
    pub fn terrain(cell: &EntropyCell) -> Self {
        if cell.lava_mu > 0 {
            Self::Lava
        } else if cell.ice_mu > 0 {
            Self::Snow
        } else if cell.water_mu >= 120 {
            Self::DeepWater
        } else if cell.water_mu > 0 {
            Self::Shallows
        } else if cell.burning || matches!(cell.material, EntropyMaterial::Rubble) {
            Self::Ash
        } else if matches!(cell.material, EntropyMaterial::Sand) {
            Self::Sand
        } else if cell.temp_d10 < -15 && cell.elevation_cm > 60 {
            Self::Snow
        } else if matches!(
            cell.material,
            EntropyMaterial::Stone | EntropyMaterial::FirebreakStone | EntropyMaterial::Bedrock
        ) {
            Self::Stone
        } else if cell.vegetation_mu > 450 || matches!(cell.material, EntropyMaterial::Timber) {
            Self::Woodland
        } else {
            Self::Meadow
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum StudioError {
    Dimensions,
    Frame(String),
    AlphaGutter(String),
}

impl std::fmt::Display for StudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for StudioError {}

pub struct StudioAtlas {
    pub image: ImageRgba,
    pub manifest: String,
    pivots: [[f32; 2]; StudioFrame::ALL.len()],
}

impl StudioAtlas {
    pub fn bake(seed: u64) -> Result<Self, StudioError> {
        let mut frames = Vec::with_capacity(StudioFrame::ALL.len());
        let mut pivots = [[INNER as f32 * 0.5; 2]; StudioFrame::ALL.len()];
        let mut exotica: Option<(StudioFrame, ImageRgba)> = None;
        for key in StudioFrame::ALL {
            let i = key as usize;
            let sprite = if let Some((recipe, rest)) = Recipe::ALL.into_iter().find_map(|r| {
                let (a, b) = StudioFrame::exotic(r);
                if key == a || key == b {
                    Some((r, a))
                } else {
                    None
                }
            }) {
                if key == rest {
                    let (idle, motion) = exotic_pair(recipe, seed)?;
                    exotica = Some((StudioFrame::exotic(recipe).1, motion));
                    idle
                } else {
                    let (motion, img) = exotica
                        .take()
                        .ok_or_else(|| StudioError::Frame(key.name().to_owned()))?;
                    if motion != key {
                        return Err(StudioError::Frame(key.name().to_owned()));
                    }
                    img
                }
            } else {
                match key {
                    StudioFrame::DeepWater
                    | StudioFrame::Shallows
                    | StudioFrame::Sand
                    | StudioFrame::Meadow
                    | StudioFrame::Woodland
                    | StudioFrame::Stone
                    | StudioFrame::Snow
                    | StudioFrame::Lava
                    | StudioFrame::Ash => ground(key, seed),
                    StudioFrame::Oak
                    | StudioFrame::Spire
                    | StudioFrame::Willow
                    | StudioFrame::Mycelium => tree(key, seed),
                    StudioFrame::Grazer
                    | StudioFrame::GrazerWalk
                    | StudioFrame::Skimmer
                    | StudioFrame::SkimmerSwim
                    | StudioFrame::Mycelite
                    | StudioFrame::MyceliteWalk
                    | StudioFrame::CrystalGrazer
                    | StudioFrame::CrystalHover
                    | StudioFrame::AetherDrift
                    | StudioFrame::AetherPulse
                    | StudioFrame::GloomStalker
                    | StudioFrame::GloomScuttle => organism(key, seed),
                    StudioFrame::CrystalCrown
                    | StudioFrame::CrystalCrownMove
                    | StudioFrame::CrystalBlade
                    | StudioFrame::CrystalBladeMove
                    | StudioFrame::DriftCrown
                    | StudioFrame::DriftCrownMove
                    | StudioFrame::DriftVeil
                    | StudioFrame::DriftVeilMove
                    | StudioFrame::GloomBramble
                    | StudioFrame::GloomBrambleMove
                    | StudioFrame::GloomRazor
                    | StudioFrame::GloomRazorMove => detailed_organism(key, seed),
                    StudioFrame::StagIdleA
                    | StudioFrame::StagIdleB
                    | StudioFrame::StagWalkA
                    | StudioFrame::StagWalkB
                    | StudioFrame::StagYoungIdleA
                    | StudioFrame::StagYoungIdleB
                    | StudioFrame::StagYoungWalkA
                    | StudioFrame::StagYoungWalkB
                    | StudioFrame::ShoalIdleA
                    | StudioFrame::ShoalIdleB
                    | StudioFrame::ShoalSwimA
                    | StudioFrame::ShoalSwimB
                    | StudioFrame::ShoalYoungIdleA
                    | StudioFrame::ShoalYoungIdleB
                    | StudioFrame::ShoalYoungSwimA
                    | StudioFrame::ShoalYoungSwimB
                    | StudioFrame::CrystalAdultIdleA
                    | StudioFrame::CrystalAdultIdleB
                    | StudioFrame::CrystalAdultWalkA
                    | StudioFrame::CrystalAdultWalkB
                    | StudioFrame::CrystalYoungIdleA
                    | StudioFrame::CrystalYoungIdleB
                    | StudioFrame::CrystalYoungWalkA
                    | StudioFrame::CrystalYoungWalkB
                    | StudioFrame::CinderAdultIdleA
                    | StudioFrame::CinderAdultIdleB
                    | StudioFrame::CinderAdultStrideA
                    | StudioFrame::CinderAdultStrideB
                    | StudioFrame::CinderElderIdleA
                    | StudioFrame::CinderElderIdleB
                    | StudioFrame::CinderElderStrideA
                    | StudioFrame::CinderElderStrideB => living_organism(key, seed),
                    StudioFrame::Boat => boat(),
                    StudioFrame::Cindercoil
                    | StudioFrame::Flintskitter
                    | StudioFrame::CalamityGlint => calamity(key),
                    _ if i >= StudioFrame::DawnHall as usize => crate::presentation::woodcut::paint(key),
                    _ => civic(key),
                }
            };
            if sprite.width != INNER
                || sprite.height != INNER
                || sprite.data.len() != INNER * INNER * 4
                || sprite.data.chunks_exact(4).filter(|p| p[3] >= 128).count() < 12
            {
                return Err(StudioError::Frame(key.name().to_owned()));
            }
            if i >= StudioFrame::Oak as usize {
                if !key.edge_to_edge() && (0..INNER).any(|u| {
                    sprite.get(u, 0)[3] > 0
                        || sprite.get(u, INNER - 1)[3] > 0
                        || sprite.get(0, u)[3] > 0
                        || sprite.get(INNER - 1, u)[3] > 0
                }) {
                    return Err(StudioError::Frame(format!(
                        "{} silhouette touches the unpadded frame",
                        key.name()
                    )));
                }
                // Orient pivots at the visible floor, but keep walk and idle at the
                // same location to avoid compensating motion twice in the renderer.
                pivots[i][1] = if matches!(
                    key,
                    StudioFrame::Skimmer
                        | StudioFrame::SkimmerSwim
                        | StudioFrame::AetherDrift
                        | StudioFrame::AetherPulse
                        | StudioFrame::DriftCrown
                        | StudioFrame::DriftCrownMove
                        | StudioFrame::DriftVeil
                        | StudioFrame::DriftVeilMove
                        | StudioFrame::CalamityGlint
                        | StudioFrame::CanopySkimmer
                        | StudioFrame::CanopySkimmerWingbeat
                        | StudioFrame::AbyssLantern
                        | StudioFrame::AbyssLanternPulse
                        | StudioFrame::Suncrest
                        | StudioFrame::SuncrestWingbeat
                        | StudioFrame::ShoalIdleA
                        | StudioFrame::ShoalIdleB
                        | StudioFrame::ShoalSwimA
                        | StudioFrame::ShoalSwimB
                        | StudioFrame::ShoalYoungIdleA
                        | StudioFrame::ShoalYoungIdleB
                        | StudioFrame::ShoalYoungSwimA
                        | StudioFrame::ShoalYoungSwimB
                ) {
                    16.
                } else {
                    27.
                };
            }
            if sprite
                .data
                .chunks_exact(4)
                .any(|p| (i < 9 && p[3] != 255) || (i >= 9 && !matches!(p[3], 0 | 255)))
            {
                return Err(StudioError::Frame(format!("{} alpha", key.name())));
            }
            frames.push((Self::slot(key), AtlasFrame {
                name: key.name().to_owned(),
                clip: key.name().to_owned(),
                frame_index: 0,
                facing: "east",
                rect: [0, 0, INNER, INNER],
                pivot_px: pivots[i],
                duration_ms: 0,
                anchors: Vec::new(),
                image: sprite,
            }));
        }
        frames.sort_unstable_by_key(|(slot,_)|*slot);
        let frames:Vec<_>=frames.into_iter().map(|(_,f)|f).collect();
        let (mut image, manifest) = pack_atlas(&frames, COLUMNS, GUTTER);
        // ICONOGRAPH extrudes four edges by design. Complete the corner guards
        // for bilinear filtering here, then validate all guards and frame bytes.
        for key in StudioFrame::ALL {
            let [x, y, w, h] = Self::frame_rect(key);
            for yy in y - GUTTER..y + h + GUTTER {
                for xx in x - GUTTER..x + w + GUTTER {
                    if xx >= x && xx < x + w && yy >= y && yy < y + h {
                        continue;
                    }
                    let pixel = image.get(xx.clamp(x, x + w - 1), yy.clamp(y, y + h - 1));
                    image.set(xx, yy, pixel);
                }
            }
        }
        let atlas = Self {
            image,
            manifest,
            pivots,
        };
        atlas.validate()?;
        Ok(atlas)
    }
    // A seventh column keeps every established 6 × 28 pixel slot in place.
    // Logical frame IDs, pivots and source recipes remain append-only.
    const fn slot(key:StudioFrame)->usize{
        let i = key as usize;
        if i < StudioFrame::Bank1 as usize {
            i/CORE_COLUMNS*COLUMNS + i%CORE_COLUMNS
        }else{
            (i-StudioFrame::Bank1 as usize)*COLUMNS+CORE_COLUMNS
        }
    }
    pub const fn frame_rect(key: StudioFrame) -> [usize; 4] {
        let i = Self::slot(key);
        [
            i % COLUMNS * CELL + GUTTER,
            i / COLUMNS * CELL + GUTTER,
            INNER,
            INNER,
        ]
    }
    pub fn rect(&self, key: StudioFrame) -> [usize; 4] {
        Self::frame_rect(key)
    }
    pub fn uv(&self, key: StudioFrame) -> [f32; 4] {
        let [x, y, w, h] = self.rect(key);
        let (sx, sy) = (self.image.width as f32, self.image.height as f32);
        [
            x as f32 / sx,
            y as f32 / sy,
            (x + w) as f32 / sx,
            (y + h) as f32 / sy,
        ]
    }
    pub fn pivot(&self, key: StudioFrame) -> [f32; 2] {
        self.pivots[key as usize]
    }

    pub fn validate(&self) -> Result<(), StudioError> {
        if self.image.width != COLUMNS * CELL
            || self.image.height != ROWS * CELL
            || self.image.data.len() != self.image.width * self.image.height * 4
        {
            return Err(StudioError::Dimensions);
        }
        for key in StudioFrame::ALL {
            let [x, y, w, h] = self.rect(key);
            for yy in y - GUTTER..y + h + GUTTER {
                for xx in x - GUTTER..x + w + GUTTER {
                    if self.image.get(xx, yy)
                        != self
                            .image
                            .get(xx.clamp(x, x + w - 1), yy.clamp(y, y + h - 1))
                    {
                        return Err(StudioError::AlphaGutter(key.name().to_owned()));
                    }
                }
            }
        }
        Ok(())
    }
}

/// Seeded tile pigments. Integer sampling makes the material bytes stable
/// across compiler/FP paths; all coordinates wrap in the 32-texel cell.
/// The colors encode art direction, not additional biome or physics state.
fn ground(key: StudioFrame, seed: u64) -> ImageRgba {
    let h = |ix: i32, iy: i32, salt: u64| -> i32 {
        use eidolith::worldforge::cosmogenesis::descriptor::hash_domain;
        (hash_domain(seed, 0x5449_4c45, salt, ix, iy, key as u32) >> 56) as i32
    };
    let noise = |x: i32, y: i32, spacing: i32, salt: u64| -> i32 {
        let n = INNER as i32 / spacing;
        let (i, j) = (x.div_euclid(spacing), y.div_euclid(spacing));
        let smooth = |a: i32| {
            let f = a.rem_euclid(spacing) * 256 / spacing;
            (f * f * (768 - 2 * f)) >> 16
        };
        let (fx, fy) = (smooth(x), smooth(y));
        let at = |i: i32, j: i32| h(i.rem_euclid(n), j.rem_euclid(n), salt);
        let mix = |a, b, f| (a * (256 - f) + b * f + 128) >> 8;
        mix(
            mix(at(i, j), at(i + 1, j), fx),
            mix(at(i, j + 1), at(i + 1, j + 1), fx),
            fy,
        ) - 128
    };
    let mut img = ImageRgba::new(INNER, INNER, [0; 4]);
    let end = INNER as i32 - 1;
    for y in 0..=end {
        for x in 0..=end {
            let clump = noise(x, y, 8, 1);
            let leaf = noise(x, y, 4, 2);
            let micro = h(x, y, 3) - 128;
            let short = noise(x, y, 2, 4);
            let bevel = (noise(x - 1, y - 1, 4, 2) - noise(x + 1, y + 1, 4, 2)) / 9;
            let (base, tone, accent): ([i32; 3], i32, [i32; 3]) = match key {
                StudioFrame::DeepWater | StudioFrame::Shallows => {
                    // Split light on the shelf. Two folded noise contours make
                    // broken caustic arcs; the moving sampler in studio_view
                    // refracts them over the live depth and sediment tint.
                    let deep = key == StudioFrame::DeepWater;
                    let drift = noise(x + clump / 42, y * 2, 8, 7);
                    let ridge = (24 - (drift + leaf / 2).abs()).max(0);
                    let cross = (21 - (clump + short / 3).abs()).max(0);
                    let glint = (ridge + cross) / if deep { 3 } else { 1 };
                    (
                        if deep { [58, 172, 191] } else { [143, 224, 205] },
                        clump / 18 + drift / 15 + micro / 58,
                        [glint, glint * 3 / 4, glint / 2],
                    )
                }
                StudioFrame::Sand => {
                    let drift = noise(x + 2 * y, y * 2, 8, 9);
                    let grit = if micro > 117 {
                        13
                    } else if micro < -119 {
                        -14
                    } else {
                        0
                    };
                    (
                        [243, 202, 135],
                        drift / 12 + short / 24 + micro / 32 + grit,
                        [2, 0, -2],
                    )
                }
                StudioFrame::Meadow => {
                    // Fine paired blade marks, and diffuse bands of clover.
                    let blades = if micro > 111 && (x + 2 * y).rem_euclid(5) < 2 {
                        11
                    } else if micro < -116 {
                        -12
                    } else {
                        0
                    };
                    (
                        [131, 181, 96],
                        clump / 12 + leaf / 16 + micro / 26 + blades,
                        [clump / 26, leaf / 24, -clump / 19],
                    )
                }
                StudioFrame::Woodland => {
                    // Dark moss and small warm patches of fallen needles below
                    // the live counted tree layer. These are not tree sprites.
                    let litter = (leaf + clump / 2 - 40).clamp(0, 72) / 7;
                    let shade = if short < -100 { -9 } else { 0 };
                    (
                        [55, 127, 86],
                        clump / 25 + leaf / 19 + bevel / 4 + micro / 22 + shade,
                        [litter + clump / 25, litter / 3, -litter / 3],
                    )
                }
                StudioFrame::Stone => {
                    // A fine directional slate grain without a tiled boulder outline.
                    let stria = noise(2 * x + y, y, 4, 11);
                    let facet = if stria > 63 && short > 31 {
                        9
                    } else if stria < -80 && micro > 62 {
                        -8
                    } else {
                        0
                    };
                    (
                        [155, 156, 169],
                        clump / 14 + leaf / 19 + stria / 17 + bevel + micro / 29 + facet,
                        [-clump / 32, 0, clump / 32],
                    )
                }
                StudioFrame::Snow => (
                    [226, 242, 248],
                    clump / 16 + leaf / 26 + micro / 36,
                    [0, 0, -clump / 30],
                ),
                StudioFrame::Lava => {
                    let ember = (leaf + clump / 2 + short / 4).max(0) / 3;
                    (
                        [215, 81, 32],
                        clump / 16 + leaf / 17 + micro / 34,
                        [ember, ember * 2, ember / 3],
                    )
                }
                _ => (
                    [65, 59, 61],
                    clump / 14 + leaf / 17 + micro / 23,
                    [clump / 23, 0, -clump / 27],
                ),
            };
            // The stock view independently mirrors U and V on adjacent tiles.
            // Opposing borders must match, and each edge must match its own
            // reflected order. Use low-contrast shared grit at the guard and
            // blend over just two pixels so the border isn't an obvious frame.
            let fx = x.min(end - x);
            let fy = y.min(end - y);
            let feather = [0, 144, 224, 256][fx.min(fy).min(3) as usize];
            let edge = (h(fx, fy, 12) - 128) / 36;
            let rgb = std::array::from_fn::<_, 3, _>(|i| {
                (base[i] + (edge * (256 - feather) + (tone + accent[i]) * feather) / 256)
                    .clamp(0, 255) as u8
            });
            img.set(x as usize, y as usize, [rgb[0], rgb[1], rgb[2], 255]);
        }
    }
    img
}

fn cfg(eye: Vec3, target: Vec3, span: f32) -> BakeConfig {
    BakeConfig {
        width: INNER,
        height: INNER,
        supersample: 1,
        eye,
        target,
        world_width: span,
        world_height: span,
        palette: PaletteKind::Forest,
        ..BakeConfig::default()
    }
}

// Keep a guaranteed transparent one-pixel perimeter and one shared placement
// contract. A shared source canvas is used for every animation pair.
fn frame(image: ImageRgba) -> ImageRgba {
    let mut out = ImageRgba::new(INNER, INNER, [0; 4]);
    for y in 1..INNER - 1 {
        for x in 1..INNER - 1 {
            let px = image.get((x - 1) * INNER / (INNER - 2), (y - 1) * INNER / (INNER - 2));
            if px[3] >= 128 {
                out.set(x, y, [px[0], px[1], px[2], 255]);
            }
        }
    }
    out
}

fn tree(key: StudioFrame, seed: u64) -> ImageRgba {
    let species = match key {
        StudioFrame::Oak => TreeSpecies::CanopyOak,
        StudioFrame::Spire => TreeSpecies::AlpineSpire,
        StudioFrame::Willow => TreeSpecies::RiparianWillow,
        _ => TreeSpecies::AbyssalMycelium,
    };
    let env = FloraEnv {
        age: 0.76,
        ..FloraEnv::default()
    };
    let t = generate_tree(species, seed ^ (key as u64).wrapping_mul(0x9e37_79b9), env);
    let pivot = (t.bmin + t.bmax) * 0.5;
    let extent = t.bmax - t.bmin;
    let span = extent.x.max(extent.y).max(extent.z) * 1.40;
    frame(bake_ortho(&t, &cfg(pivot + Vec3::new(1.6, 2.2, 5.5), pivot, span)).sprite)
}

fn organism(key: StudioFrame, seed: u64) -> ImageRgba {
    let (kind, ordinal, hue) = match key {
        StudioFrame::Grazer | StudioFrame::GrazerWalk => (Kind::VerdantStag, 41, 66.0),
        StudioFrame::Skimmer | StudioFrame::SkimmerSwim => (Kind::AbyssShoal, 88, 173.0),
        StudioFrame::CrystalGrazer | StudioFrame::CrystalHover => {
            (Kind::CrystalGrazer, Kind::CrystalGrazer as u32, 270.)
        }
        StudioFrame::AetherDrift | StudioFrame::AetherPulse => {
            (Kind::AetherDrift, Kind::AetherDrift as u32, 194.)
        }
        StudioFrame::GloomStalker | StudioFrame::GloomScuttle => {
            (Kind::GloomStalker, Kind::GloomStalker as u32, 14.)
        }
        _ => (Kind::LanternMycelith, 26, 321.0),
    };
    let (king, plan, _) = kind.template();
    let moving = key == StudioFrame::bestiary(kind).1;
    let org = ExpressedOrganism::from_seed_kingdom_plan(
        seed,
        ordinal,
        king,
        plan,
        DevelopmentalStage::MatureAdult,
    );
    let pal = generate_bio_palette(
        king,
        org.hue_primary_deg,
        org.hue_accent_deg,
        org.blueprint.affliction.as_ref(),
    );
    let rest = evaluate_creature_pose(&org, CreatureClip::Idle, 0);
    let rest_sdf = build_organism_sdf(&org, &pal, &rest.hints, -0.28, 0.0);
    let (eye, target, span) = rest_sdf.auto_camera(0.30);
    // Freeze the camera and translation across the pair to reflect limb motion
    // rather than sliding the root in the atlas. The simulation owns translation.
    let pose = if moving {
        evaluate_creature_pose(&org, CreatureClip::Walk, 2)
    } else {
        rest
    };
    let sdf = build_organism_sdf(&org, &pal, &pose.hints, -0.28, 0.0);
    let template = SharedSpeciesTemplate::from_baked(
        org.blueprint.names.species_code.clone(),
        bake_creature_ortho(&sdf, &cfg(eye, target, span), &pal).sprite,
        org.hue_primary_deg,
    );
    frame(template.instantiate_variant(hue, 0.0))
}

// Authored close phenotypes use the stock Ethelia body plans, animation and
// voxel-style lighting. The variants change silhouette, not just palette.
fn detailed_organism(key: StudioFrame, seed: u64) -> ImageRgba {
    use StudioFrame::*;
    let (index, moving) = match key {
        CrystalCrown => (0, false),
        CrystalCrownMove => (0, true),
        CrystalBlade => (1, false),
        CrystalBladeMove => (1, true),
        DriftCrown => (2, false),
        DriftCrownMove => (2, true),
        DriftVeil => (3, false),
        DriftVeilMove => (3, true),
        GloomBramble => (4, false),
        GloomBrambleMove => (4, true),
        GloomRazor => (5, false),
        GloomRazorMove => (5, true),
        _ => unreachable!("caller chooses an appended detail frame"),
    };
    let (kind, elongated, limbs, thickness, crown, crest, hue, accent) = [
        (
            Kind::CrystalGrazer,
            0.79,
            0.95,
            1.30,
            0.90,
            0.85,
            210.0,
            175.0,
        ),
        (
            Kind::CrystalGrazer,
            1.55,
            1.18,
            0.62,
            0.32,
            0.42,
            268.0,
            312.0,
        ),
        (
            Kind::AetherDrift,
            0.68,
            0.54,
            1.48,
            0.65,
            0.76,
            171.0,
            123.0,
        ),
        (
            Kind::AetherDrift,
            1.65,
            1.56,
            0.67,
            0.30,
            0.60,
            201.0,
            275.0,
        ),
        (Kind::GloomStalker, 0.78, 1.23, 1.48, 0.92, 0.84, 33.0, 59.0),
        (
            Kind::GloomStalker,
            1.64,
            0.64,
            0.66,
            0.29,
            0.55,
            14.0,
            344.0,
        ),
    ][index];
    let (king, plan, _) = kind.template();
    let mut org = ExpressedOrganism::from_seed_kingdom_plan(
        seed ^ 0xa37e_c402_2ee1_8f73,
        170 + index as u32,
        king,
        plan,
        DevelopmentalStage::MatureAdult,
    );
    org.elongation = elongated;
    org.limb_length = limbs;
    org.limb_thickness = thickness;
    org.cranial_ornament_kind = if index % 2 == 0 { 4 } else { 2 };
    org.cranial_ornament_size = crown;
    org.dorsal_feature_kind = if index % 2 == 0 { 3 } else { 1 };
    org.dorsal_feature_size = crest;
    org.hue_primary_deg = hue;
    org.hue_accent_deg = accent;
    let pal = generate_bio_palette(king, hue, accent, None);
    let rest = evaluate_creature_pose(&org, CreatureClip::Idle, 0);
    let silhouette = |hints: &eidolith_ethelia::anatomy::PoseHints| {
        use eidolith_prometheus::math::Quat;
        let mut sdf = build_organism_sdf(&org, &pal, hints, -0.34, 0.0);
        let o = Vec3::new(hints.root_x, hints.body_bob, 0.0);
        let pigment = pal.accent_lin;
        let mut spur = |a: [f32; 3], b: [f32; 3], root, tip, glow| {
            sdf.push_cone(
                o + Vec3::new(a[0], a[1], a[2]),
                o + Vec3::new(b[0], b[1], b[2]),
                root,
                tip,
                0.012,
                6,
                4,
                pigment,
                glow,
            );
        };
        match index {
            // A crystalline crown of three bold prongs versus a raked,
            // laterally split blade chassis. Both grow off the same core.
            0 => {
                for (x, z, s) in [(-0.23, 0.0, -1.0), (0.21, -0.08, 1.0), (0.06, 0.16, 0.0)] {
                    spur(
                        [x * 0.45, 0.78, z],
                        [x + s * 0.12, 1.38, z * 1.1],
                        0.132,
                        0.019,
                        0.48,
                    );
                }
            }
            1 => {
                for direction in [-1.0, 1.0] {
                    spur(
                        [0.0, 0.70, 0.13 * direction],
                        [0.71 * direction, 0.46, 0.27 * direction],
                        0.14,
                        0.019,
                        0.53,
                    );
                    spur(
                        [0.27 * direction, 0.58, 0.17 * direction],
                        [0.53 * direction, 0.89, 0.28 * direction],
                        0.085,
                        0.013,
                        0.48,
                    );
                }
            }
            // Wide bloom plus lobes, versus long articulated trailing veils.
            2 => {
                for sign in [-1.0f32, 1.0] {
                    let flare = 0.90 + 0.10 * hints.pulse_scale;
                    sdf.push_ellipsoid(
                        o + Vec3::new(sign * 0.37 * flare, 0.82, 0.14),
                        Quat::from_euler_xyz(0.0, 0.0, sign * 0.27),
                        Vec3::new(0.29, 0.12, 0.25),
                        0.026,
                        6,
                        4,
                        pigment,
                        0.66,
                    );
                }
            }
            3 => {
                for side in [-1.0f32, 0.0, 1.0] {
                    let sway = (hints.tail_phase + side).sin() * 0.12;
                    spur(
                        [0.18 * side, 0.59, 0.05],
                        [side * 0.23 + sway, 0.10, 0.16],
                        0.075,
                        0.055,
                        0.61,
                    );
                    spur(
                        [side * 0.23 + sway, 0.10, 0.16],
                        [0.34 * side + 1.5 * sway, -0.35, 0.15],
                        0.055,
                        0.018,
                        0.73,
                    );
                }
            }
            // The real arthropod SDF already responds strongly to the
            // elongated/thick variants, so do not occlude its gait.
            _ => {}
        }
        sdf.recompute_bounds();
        sdf
    };
    let rest_sdf = silhouette(&rest.hints);
    let (eye, target, span) = rest_sdf.auto_camera(0.39);
    let pose = if moving {
        evaluate_creature_pose(&org, CreatureClip::Walk, 2)
    } else {
        rest
    };
    let sdf = silhouette(&pose.hints);
    frame(bake_creature_ortho(&sdf, &cfg(eye, target, span), &pal).sprite)
}

/// Multi-frame procedural creature rigs using ETHELIA's anatomy/pose pipeline
/// plus structural SDF appendages differentiating families and life stages.
fn living_organism(key: StudioFrame, seed: u64) -> ImageRgba {
    use StudioFrame::*;
    let (family, young_or_elder, phase) = match key {
        StagIdleA => (0, false, 0),
        StagIdleB => (0, false, 1),
        StagWalkA => (0, false, 2),
        StagWalkB => (0, false, 3),
        StagYoungIdleA => (0, true, 0),
        StagYoungIdleB => (0, true, 1),
        StagYoungWalkA => (0, true, 2),
        StagYoungWalkB => (0, true, 3),
        ShoalIdleA => (1, false, 0),
        ShoalIdleB => (1, false, 1),
        ShoalSwimA => (1, false, 2),
        ShoalSwimB => (1, false, 3),
        ShoalYoungIdleA => (1, true, 0),
        ShoalYoungIdleB => (1, true, 1),
        ShoalYoungSwimA => (1, true, 2),
        ShoalYoungSwimB => (1, true, 3),
        CrystalAdultIdleA => (2, false, 0),
        CrystalAdultIdleB => (2, false, 1),
        CrystalAdultWalkA => (2, false, 2),
        CrystalAdultWalkB => (2, false, 3),
        CrystalYoungIdleA => (2, true, 0),
        CrystalYoungIdleB => (2, true, 1),
        CrystalYoungWalkA => (2, true, 2),
        CrystalYoungWalkB => (2, true, 3),
        CinderAdultIdleA => (3, false, 0),
        CinderAdultIdleB => (3, false, 1),
        CinderAdultStrideA => (3, false, 2),
        CinderAdultStrideB => (3, false, 3),
        CinderElderIdleA => (3, true, 0),
        CinderElderIdleB => (3, true, 1),
        CinderElderStrideA => (3, true, 2),
        CinderElderStrideB => (3, true, 3),
        _ => unreachable!("caller selects a living bestiary frame"),
    };
    let (king, plan, stage, ordinal, hue, accent, yaw) = match (family, young_or_elder) {
        (0, false) => (
            eidolith_ethelia::taxonomy::KingdomId::VerdantWoodlands,
            eidolith_ethelia::taxonomy::BodyPlan::CervidQuadruped,
            DevelopmentalStage::MatureAdult,
            41,
            88.0,
            42.0,
            -0.30,
        ),
        (0, true) => (
            eidolith_ethelia::taxonomy::KingdomId::VerdantWoodlands,
            eidolith_ethelia::taxonomy::BodyPlan::CervidQuadruped,
            DevelopmentalStage::Juvenile,
            41,
            96.0,
            55.0,
            -0.30,
        ),
        (1, false) => (
            eidolith_ethelia::taxonomy::KingdomId::OceanicAbyssal,
            eidolith_ethelia::taxonomy::BodyPlan::AquaticPelagic,
            DevelopmentalStage::MatureAdult,
            88,
            188.0,
            152.0,
            -0.26,
        ),
        (1, true) => (
            eidolith_ethelia::taxonomy::KingdomId::OceanicAbyssal,
            eidolith_ethelia::taxonomy::BodyPlan::AquaticPelagic,
            DevelopmentalStage::Juvenile,
            88,
            196.0,
            165.0,
            -0.26,
        ),
        (2, false) => (
            eidolith_ethelia::taxonomy::KingdomId::CrystallineCaverns,
            eidolith_ethelia::taxonomy::BodyPlan::CrystallineConstruct,
            DevelopmentalStage::MatureAdult,
            Kind::CrystalGrazer as u32,
            262.0,
            192.0,
            -0.34,
        ),
        (2, true) => (
            eidolith_ethelia::taxonomy::KingdomId::CrystallineCaverns,
            eidolith_ethelia::taxonomy::BodyPlan::CrystallineConstruct,
            DevelopmentalStage::Juvenile,
            Kind::CrystalGrazer as u32,
            274.0,
            210.0,
            -0.34,
        ),
        (3, false) => (
            eidolith_ethelia::taxonomy::KingdomId::VolcanicExtreme,
            eidolith_ethelia::taxonomy::BodyPlan::ArmoredCarapace,
            DevelopmentalStage::MatureAdult,
            Recipe::CinderShell as u32 + 200,
            22.0,
            46.0,
            -0.38,
        ),
        _ => (
            eidolith_ethelia::taxonomy::KingdomId::VolcanicExtreme,
            eidolith_ethelia::taxonomy::BodyPlan::ArmoredCarapace,
            DevelopmentalStage::Elder,
            Recipe::CinderShell as u32 + 200,
            12.0,
            52.0,
            -0.38,
        ),
    };
    let mut org = ExpressedOrganism::from_seed_kingdom_plan(
        seed ^ 0x4b1d_72c9_0012_a8f1,
        ordinal,
        king,
        plan,
        stage,
    );
    org.hue_primary_deg = hue;
    org.hue_accent_deg = accent;
    if family == 0 && !young_or_elder {
        org.limb_length = 1.28;
        org.elongation = 1.24;
        org.cranial_ornament_kind = 3;
        org.cranial_ornament_size = 0.92;
    } else if family == 0 {
        org.limb_length = 0.86;
        org.elongation = 0.82;
        org.cranial_ornament_kind = 0;
        org.cranial_ornament_size = 0.0;
    } else if family == 1 && !young_or_elder {
        org.elongation = 1.48;
        org.dorsal_feature_size = 0.95;
    } else if family == 1 {
        org.elongation = 0.78;
        org.dorsal_feature_size = 0.32;
    } else if family == 2 && !young_or_elder {
        org.limb_thickness = 1.32;
        org.dorsal_feature_size = 0.96;
    } else if family == 2 {
        org.limb_thickness = 0.92;
        org.dorsal_feature_size = 0.25;
        org.elongation = 0.76;
    } else if family == 3 && !young_or_elder {
        org.elongation = 1.05;
        org.dorsal_feature_size = 0.55;
    } else {
        org.elongation = 1.22;
        org.dorsal_feature_size = 0.98;
    }
    let pal = generate_bio_palette(king, hue, accent, None);
    let (clip, sample) = match phase {
        0 => (CreatureClip::Idle, 0),
        1 => (CreatureClip::Idle, 2),
        2 => (CreatureClip::Walk, 1),
        _ => (CreatureClip::Walk, 5),
    };
    let build = |p_clip, p_sample, p_phase: u8| {
        use eidolith_prometheus::math::Quat;
        let posed = evaluate_creature_pose(&org, p_clip, p_sample);
        let h = &posed.hints;
        let mut sdf = build_organism_sdf(&org, &pal, h, yaw, 0.0);
        let bob = match p_phase {
            0 => 0.0,
            1 => 0.075,
            2 => 0.04,
            _ => -0.035,
        };
        let swing = match p_phase {
            0 => 0.0,
            1 => 0.14,
            2 => 0.26,
            _ => -0.26,
        };
        let o = Vec3::new(h.root_x, h.body_bob + bob, 0.0);
        let accent_col = pal.accent_lin;
        let body_col = pal.primary_lin;
        let cone = |sdf: &mut eidolith_ethelia::anatomy::OrganismSdf,
                    a: [f32; 3],
                    b: [f32; 3],
                    r0,
                    r1,
                    col,
                    glow| {
            sdf.push_cone(
                o + Vec3::new(a[0], a[1], a[2]),
                o + Vec3::new(b[0], b[1], b[2]),
                r0,
                r1,
                0.012,
                6,
                4,
                col,
                glow,
            );
        };
        match (family, young_or_elder) {
            (0, false) => {
                for side in [-1.0f32, 1.0] {
                    let nod = bob * 1.4;
                    cone(
                        &mut sdf,
                        [0.36, 0.96 + nod, side * 0.10],
                        [0.24 - swing * 0.18, 1.56 + nod, side * 0.34],
                        0.058,
                        0.018,
                        [0.82, 0.72, 0.48],
                        0.0,
                    );
                    cone(
                        &mut sdf,
                        [0.29, 1.24 + nod, side * 0.22],
                        [0.52, 1.48 + nod, side * 0.42],
                        0.042,
                        0.015,
                        [0.88, 0.78, 0.54],
                        0.0,
                    );
                    let step = swing * side;
                    cone(
                        &mut sdf,
                        [0.26, 0.46, side * 0.14],
                        [0.30 + step, 0.04, side * 0.16],
                        0.068,
                        0.042,
                        body_col,
                        0.0,
                    );
                    cone(
                        &mut sdf,
                        [-0.28, 0.46, side * 0.14],
                        [-0.32 - step, 0.04, side * 0.16],
                        0.072,
                        0.044,
                        body_col,
                        0.0,
                    );
                }
            }
            (0, true) => {
                for side in [-1.0f32, 1.0] {
                    cone(
                        &mut sdf,
                        [0.20, 0.72, side * 0.12],
                        [0.10 - swing * 0.14, 0.96, side * 0.28],
                        0.055,
                        0.024,
                        accent_col,
                        0.0,
                    );
                    let step = swing * side * 0.75;
                    cone(
                        &mut sdf,
                        [0.16, 0.34, side * 0.12],
                        [0.18 + step, 0.06, side * 0.13],
                        0.056,
                        0.036,
                        body_col,
                        0.0,
                    );
                    cone(
                        &mut sdf,
                        [-0.18, 0.34, side * 0.12],
                        [-0.20 - step, 0.06, side * 0.13],
                        0.056,
                        0.036,
                        body_col,
                        0.0,
                    );
                }
            }
            (1, false) => {
                let tail_sway = swing * 1.15;
                cone(
                    &mut sdf,
                    [0.02, 0.66, 0.0],
                    [-0.28, 1.26, tail_sway * 0.4],
                    0.15,
                    0.022,
                    accent_col,
                    0.26,
                );
                for fork in [-1.0f32, 1.0] {
                    cone(
                        &mut sdf,
                        [-0.56, 0.52, 0.0],
                        [-1.08, 0.54 + fork * 0.42, tail_sway],
                        0.12,
                        0.020,
                        accent_col,
                        0.32,
                    );
                    cone(
                        &mut sdf,
                        [0.16, 0.44, fork * 0.18],
                        [-0.18, 0.32 + swing * 0.20 * fork, fork * 0.56],
                        0.082,
                        0.020,
                        accent_col,
                        0.18,
                    );
                }
            }
            (1, true) => {
                let tail_sway = swing * 1.0;
                sdf.push_ellipsoid(
                    o + Vec3::new(-0.48, 0.48, tail_sway * 0.8),
                    Quat::from_euler_xyz(0.0, tail_sway * 0.7, 0.0),
                    Vec3::new(0.22, 0.24, 0.09),
                    0.025,
                    6,
                    4,
                    accent_col,
                    0.35,
                );
            }
            (2, false) => {
                let glow = if p_phase == 1 { 0.72 } else { 0.36 };
                for (dx, dy, dz, s) in [
                    (-0.18, 1.48, 0.0, 0.15),
                    (0.14, 1.38, 0.16, 0.13),
                    (0.04, 1.24, -0.22, 0.12),
                ] {
                    cone(
                        &mut sdf,
                        [dx * 0.4, 0.68, dz * 0.6],
                        [dx - swing * 0.10, dy + bob, dz],
                        s,
                        0.020,
                        accent_col,
                        glow,
                    );
                }
                for side in [-1.0f32, 1.0] {
                    let step = swing * side * 0.85;
                    cone(
                        &mut sdf,
                        [0.24, 0.42, side * 0.20],
                        [0.26 + step, 0.03, side * 0.24],
                        0.095,
                        0.068,
                        body_col,
                        0.0,
                    );
                    cone(
                        &mut sdf,
                        [-0.24, 0.42, side * 0.20],
                        [-0.26 - step, 0.03, side * 0.24],
                        0.095,
                        0.068,
                        body_col,
                        0.0,
                    );
                }
            }
            (2, true) => {
                let glow = if p_phase == 1 { 0.68 } else { 0.30 };
                sdf.push_ellipsoid(
                    o + Vec3::new(0.0, 0.36, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(0.38, 0.26, 0.32),
                    0.04,
                    6,
                    4,
                    body_col,
                    0.08,
                );
                cone(
                    &mut sdf,
                    [0.0, 0.56, 0.0],
                    [0.06 - swing * 0.08, 0.80 + bob, 0.0],
                    0.12,
                    0.032,
                    accent_col,
                    glow,
                );
            }
            (3, false) => {
                let glow = if p_phase == 1 { 0.88 } else { 0.42 };
                sdf.push_ellipsoid(
                    o + Vec3::new(0.0, 0.58, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(0.56, 0.28, 0.48),
                    0.03,
                    6,
                    4,
                    [0.22, 0.16, 0.16],
                    0.04,
                );
                cone(
                    &mut sdf,
                    [0.0, 0.72, 0.0],
                    [0.0, 0.96 + bob, 0.0],
                    0.22,
                    0.09,
                    [1.0, 0.44, 0.12],
                    glow,
                );
                for side in [-1.0f32, 1.0] {
                    let step = swing * side * 0.8;
                    cone(
                        &mut sdf,
                        [0.30, 0.38, side * 0.34],
                        [0.44 + step, 0.04, side * 0.52],
                        0.085,
                        0.048,
                        [0.28, 0.20, 0.18],
                        0.0,
                    );
                    cone(
                        &mut sdf,
                        [-0.24, 0.38, side * 0.34],
                        [-0.36 - step, 0.04, side * 0.52],
                        0.085,
                        0.048,
                        [0.28, 0.20, 0.18],
                        0.0,
                    );
                }
            }
            _ => {
                let glow = if p_phase == 1 { 0.98 } else { 0.58 };
                sdf.push_ellipsoid(
                    o + Vec3::new(0.0, 0.62, 0.0),
                    Quat::IDENTITY,
                    Vec3::new(0.68, 0.32, 0.58),
                    0.03,
                    6,
                    4,
                    [0.18, 0.12, 0.14],
                    0.08,
                );
                for k in 0..4 {
                    let ang = k as f32 * std::f32::consts::FRAC_PI_2 + 0.4;
                    let (cx, cz) = (ang.cos() * 0.36, ang.sin() * 0.30);
                    cone(
                        &mut sdf,
                        [cx * 0.7, 0.76, cz * 0.7],
                        [cx * 1.45 - swing * 0.08, 1.24 + bob, cz * 1.45],
                        0.15,
                        0.030,
                        [1.0, 0.56, 0.18],
                        glow,
                    );
                }
                for side in [-1.0f32, 1.0] {
                    let step = swing * side * 0.85;
                    cone(
                        &mut sdf,
                        [0.34, 0.38, side * 0.38],
                        [0.52 + step, 0.04, side * 0.58],
                        0.095,
                        0.052,
                        [0.24, 0.16, 0.16],
                        0.08,
                    );
                    cone(
                        &mut sdf,
                        [-0.28, 0.38, side * 0.38],
                        [-0.44 - step, 0.04, side * 0.58],
                        0.095,
                        0.052,
                        [0.24, 0.16, 0.16],
                        0.08,
                    );
                }
            }
        }
        sdf.recompute_bounds();
        sdf
    };
    let rest_sdf = build(CreatureClip::Idle, 0, 0);
    let (eye, target, span) = rest_sdf.auto_camera(0.36);
    let sdf = build(clip, sample, phase);
    frame(bake_creature_ortho(&sdf, &cfg(eye, target, span * 1.08), &pal).sprite)
}

/// Bake a representative using the exact live species factory and biome
/// recipe. Standard qualifying habitat samples establish art lineage, not
/// spawned units or proof these habitats occurred on a particular map.
fn exotic_pair(recipe: Recipe, seed: u64) -> Result<(ImageRgba, ImageRgba), StudioError> {
    let (profile, king, plan, diet) = recipe.template();
    let base = EntropyCell {
        material: EntropyMaterial::Soil,
        temp_d10: 210,
        vegetation_mu: 500,
        soil_moisture_mu: 470,
        ..Default::default()
    };
    let (cell, art_hue, yaw) = match recipe {
        Recipe::CanopySkimmer => (base, 121., -0.28),
        Recipe::MireJelly => (
            EntropyCell {
                soil_moisture_mu: 815,
                ..base
            },
            301.,
            0.21,
        ),
        Recipe::QuartzSerpent => (
            EntropyCell {
                material: EntropyMaterial::Stone,
                soil_moisture_mu: 190,
                ..base
            },
            257.,
            -0.51,
        ),
        Recipe::AbyssLantern => (
            EntropyCell {
                material: EntropyMaterial::Sand,
                water_mu: 500,
                soil_moisture_mu: 850,
                ..base
            },
            213.,
            -0.18,
        ),
        Recipe::CinderShell => (
            EntropyCell {
                material: EntropyMaterial::Stone,
                temp_d10: 365,
                soil_moisture_mu: 80,
                ..base
            },
            37.,
            -0.39,
        ),
        Recipe::Suncrest => (
            EntropyCell {
                material: EntropyMaterial::Stone,
                elevation_cm: 1400,
                temp_d10: 155,
                ..base
            },
            59.,
            0.63,
        ),
    };
    let org =
        generate_procedural_specimen(seed, [42, 42], recipe as u32, profile, king, plan, cell)
            .map_err(|_| StudioError::Frame(format!("{} representative", recipe.label())))?
            .organism;
    if org.diet != diet || org.blueprint.plan != plan || org.blueprint.kingdom != king {
        return Err(StudioError::Frame(format!("{} anatomy", recipe.label())));
    }
    let palette = generate_bio_palette(
        king,
        org.hue_primary_deg,
        org.hue_accent_deg,
        org.blueprint.affliction.as_ref(),
    );
    let idle_pose = evaluate_creature_pose(&org, CreatureClip::Idle, 0);
    let idle_scene = build_organism_sdf(&org, &palette, &idle_pose.hints, yaw, 0.);
    let (eye, at, span) = idle_scene.auto_camera(0.36);
    let cfg = cfg(eye, at, span * 1.08);
    let render = |scene: &eidolith_ethelia::anatomy::OrganismSdf| {
        let sprite = bake_creature_ortho(scene, &cfg, &palette).sprite;
        frame(
            SharedSpeciesTemplate::from_baked(
                org.blueprint.names.species_code.clone(),
                sprite,
                org.hue_primary_deg,
            )
            .instantiate_variant(art_hue, 0.05),
        )
    };
    let idle = render(&idle_scene);
    let mut best = None;
    // Stock Ethelia clip poses, sampled under a single camera without
    // baked root motion. Select a visible motion beat, not a color-only change.
    for (clip, index) in [
        (CreatureClip::Walk, 2),
        (CreatureClip::Walk, 5),
        (CreatureClip::Run, 3),
        (CreatureClip::Curious, 2),
    ] {
        let pose = evaluate_creature_pose(&org, clip, index);
        let scene = build_organism_sdf(&org, &palette, &pose.hints, yaw, 0.);
        let candidate = render(&scene);
        let delta = idle
            .data
            .chunks_exact(4)
            .zip(candidate.data.chunks_exact(4))
            .filter(|(a, b)| a[3] != b[3])
            .count();
        if delta >= 10 {
            return Ok((idle, candidate));
        }
        if best.as_ref().map_or(true, |(d, _)| delta > *d) {
            best = Some((delta, candidate));
        }
    }
    let (_, motion) =
        best.ok_or_else(|| StudioError::Frame(format!("{} motion", recipe.label())))?;
    Ok((idle, motion))
}

/// A small clinker-built voyage boat. Upper hull, contrasting deck, mast,
/// ochre wind-filled sail and dark stern remain readable as separate masses.
struct VoyageBoat;
impl SdfScene for VoyageBoat {
    fn eval(&self, p: Vec3) -> SdfHit {
        let v = Vec3::new;
        let hit = |dist, mat_id, tint| SdfHit {
            dist,
            mat_id,
            tint,
            uv: [p.x, p.y],
            emissive: 0.,
        };
        let bark = [1.32, 0.93, 0.69];
        let rim = [1.55, 1.16, 0.70];
        let hull = sd_ellipsoid(p, v(0., 0.23, 0.), v(0.87, 0.23, 0.31)).max(p.y - 0.32);
        let deck = sd_ellipsoid(p, v(0., 0.33, 0.), v(0.79, 0.055, 0.27));
        let mast = sd_capsule(p, v(-0.09, 0.30, 0.), v(-0.09, 1.21, 0.), 0.026);
        // Triangular sail cut from a curved section, overlapping the mast.
        let sail = sd_round_box(p, v(0.19, 0.80, -0.02), v(0.35, 0.37, 0.048), 0.02)
            .max((p.x + 0.84 * (p.y - 0.55) - 0.50) * 0.76);
        let trim = sd_round_box(p, v(0.18, 0.48, -0.075), v(0.32, 0.037, 0.037), 0.015);
        let stern = sd_round_box(p, v(-0.65, 0.34, 0.), v(0.12, 0.10, 0.15), 0.035);
        hit(hull, 1, bark)
            .union(hit(deck, 1, rim))
            .union(hit(mast, 1, rim))
            .union(hit(sail, 7, [2.12, 1.30, 0.53]))
            .union(hit(trim, 7, [0.91, 0.63, 0.52]))
            .union(hit(stern, 1, bark))
    }
}
fn boat() -> ImageRgba {
    let target = Vec3::new(0., 0.60, 0.);
    frame(
        bake_ortho(
            &VoyageBoat,
            &cfg(target + Vec3::new(0.8, 2.1, 5.0), target, 2.34),
        )
        .sprite,
    )
}

/// Original silhouettes assembled from MORPHOS body masses, limbs and
/// planes. These cards depict one articulated pose, not motion clips.
struct CalamityScene(StudioFrame);
impl SdfScene for CalamityScene {
    fn eval(&self, p: Vec3) -> SdfHit {
        let v = Vec3::new;
        let hit = |dist, mat_id, tint, emissive| SdfHit {
            dist,
            mat_id,
            tint,
            uv: [p.x, p.z],
            emissive,
        };
        let hull = |c, r, mat, tint| hit(sd_ellipsoid(p, c, r), mat, tint, 0.);
        let joint = |a, b, r, mat, tint| hit(sd_capsule(p, a, b, r), mat, tint, 0.);
        let flame = [1.60, 0.69, 0.36];
        let smoky = [1.10, 0.74, 0.66];
        let basalt = [0.66, 0.82, 0.93];
        let flint = [1.04, 1.08, 1.26];
        match self.0 {
            StudioFrame::Cindercoil => {
                let mut dragon = hull(v(-0.12, 0.69, 0.), v(0.54, 0.27, 0.30), 10, flame)
                    .union(joint(v(0.20, 0.72, 0.), v(0.53, 1.06, 0.), 0.16, 10, flame))
                    .union(hull(v(0.66, 1.08, 0.), v(0.27, 0.15, 0.15), 10, flame))
                    .union(joint(
                        v(0.70, 1.03, 0.),
                        v(0.98, 1.01, 0.),
                        0.087,
                        10,
                        smoky,
                    ))
                    .union(joint(
                        v(-0.43, 0.68, 0.),
                        v(-0.86, 0.55, -0.04),
                        0.135,
                        10,
                        flame,
                    ))
                    .union(joint(
                        v(-0.86, 0.55, -0.04),
                        v(-1.22, 0.63, -0.08),
                        0.09,
                        10,
                        smoky,
                    ))
                    .union(joint(
                        v(-1.22, 0.63, -0.08),
                        v(-1.45, 0.85, -0.06),
                        0.054,
                        10,
                        flame,
                    ));
                for sign in [-1., 1.] {
                    dragon = dragon.union(joint(
                        v(0.51, 1.18, sign * 0.082),
                        v(0.36, 1.38, sign * 0.13),
                        0.037,
                        2,
                        [1.28, 1.12, 0.85],
                    ));
                    dragon = dragon
                        .union(joint(
                            v(0.10, 0.62, 0.18 * sign),
                            v(0.30, 0.28, 0.28 * sign),
                            0.08,
                            10,
                            flame,
                        ))
                        .union(joint(
                            v(-0.40, 0.60, 0.15 * sign),
                            v(-0.25, 0.25, 0.28 * sign),
                            0.10,
                            10,
                            smoky,
                        ));
                    // Angled wings end in a bony leading edge and taper to
                    // the rear, revealing a deliberate change in silhouette.
                    let w1 = v(-0.05, 0.77, 0.14 * sign);
                    let w2 = v(-0.35, 1.24, 0.82 * sign);
                    let w3 = v(-0.91, 1.37, 0.97 * sign);
                    dragon = dragon
                        .union(joint(w1, w2, 0.067, 10, smoky))
                        .union(joint(w2, w3, 0.046, 10, smoky));
                    let u = p.z * sign;
                    let back = p.x + 0.78 + 0.12 * u;
                    let lead = -0.02 - 0.72 * u - p.x;
                    let y_mid = 0.74 + 0.59 * u;
                    let wing = ((p.y - y_mid).abs() - 0.035)
                        .max(-back)
                        .max(-lead)
                        .max(0.15 - u)
                        .max(u - 1.00);
                    dragon = dragon.union(hit(wing, 7, [1.65, 0.55, 0.39], 0.015));
                    dragon = dragon.union(hit(
                        (p - v(0.77, 1.115, 0.125 * sign)).length() - 0.040,
                        10,
                        [1.45, 0.69, 0.43],
                        0.32,
                    ));
                }
                dragon
            }
            StudioFrame::Flintskitter => {
                let mut crawler = hull(v(-0.20, 0.49, 0.), v(0.67, 0.38, 0.48), 2, basalt)
                    .union(hull(v(0.52, 0.35, 0.), v(0.29, 0.20, 0.28), 2, flint))
                    .union(joint(
                        v(0.66, 0.34, -0.14),
                        v(0.93, 0.25, -0.23),
                        0.07,
                        2,
                        basalt,
                    ))
                    .union(joint(
                        v(0.66, 0.34, 0.14),
                        v(0.93, 0.25, 0.23),
                        0.07,
                        2,
                        basalt,
                    ));
                for i in 0..4 {
                    let x = 0.19 - i as f32 * 0.25;
                    // Four slate plates preserve a faceted shell in the tiny sprite.
                    let plate = sd_round_box(
                        p,
                        v(x, 0.72 - i as f32 * 0.025, 0.),
                        v(0.14, 0.15, 0.29),
                        0.075,
                    );
                    crawler = crawler.union(hit(plate, 2, flint, 0.));
                }
                for sign in [-1., 1.] {
                    for i in 0..3 {
                        let x = 0.26 - i as f32 * 0.32;
                        let footx = x + 0.26 - i as f32 * 0.20;
                        let knee = v(x - 0.04, 0.48, sign * (0.64 + i as f32 * 0.035));
                        let foot = v(footx, 0.08, sign * (0.81 + i as f32 * 0.035));
                        crawler = crawler
                            .union(joint(v(x, 0.34, 0.32 * sign), knee, 0.105, 2, basalt))
                            .union(joint(knee, foot, 0.075, 2, flint));
                    }
                    crawler = crawler.union(hit(
                        (p - v(0.67, 0.42, 0.21 * sign)).length() - 0.063,
                        6,
                        [0.73, 1.41, 1.83],
                        0.24,
                    ));
                }
                crawler
            }
            _ => {
                let d = p - v(0., 0.48, 0.);
                let core = d.x.abs() * 0.64 + d.y.abs() + d.z.abs() - 0.34;
                let horizontal = sd_ellipsoid(p, v(0., 0.48, 0.), v(0.64, 0.035, 0.04));
                let vertical = sd_ellipsoid(p, v(0., 0.48, 0.), v(0.035, 0.42, 0.035));
                hit(
                    core.min(horizontal).min(vertical),
                    6,
                    [1.40, 1.07, 0.77],
                    0.73,
                )
            }
        }
    }
}

fn calamity(key: StudioFrame) -> ImageRgba {
    let (target, eye, span) = match key {
        StudioFrame::Cindercoil => (Vec3::new(-0.18, 0.68, 0.), Vec3::new(0.60, 1.90, 5.0), 2.94),
        StudioFrame::Flintskitter => (Vec3::new(-0.04, 0.38, 0.), Vec3::new(2.05, 2.15, 4.6), 2.47),
        _ => (Vec3::new(0., 0.48, 0.), Vec3::new(0.6, 0.7, 4.5), 1.64),
    };
    frame(bake_ortho(&CalamityScene(key), &cfg(eye, target, span)).sprite)
}

struct SettlementScene(StudioFrame);
impl SdfScene for SettlementScene {
    fn eval(&self, p: Vec3) -> SdfHit {
        let make = |dist, mat_id, tint| SdfHit {
            dist,
            mat_id,
            tint,
            uv: [p.x, p.z],
            emissive: 0.,
        };
        let cub = |center, half, mat, tint| make(sd_round_box(p, center, half, 0.035), mat, tint);
        let v = |x, y, z| Vec3::new(x, y, z);
        let stone = [0.96, 1., 1.05];
        let roof = [1.27, 0.73, 0.58];
        let timber = [1.09, 0.88, 0.70];
        match self.0 {
            StudioFrame::Hut | StudioFrame::Hall | StudioFrame::Fort => {
                let (w, h, z) = match self.0 {
                    StudioFrame::Hut => (0.62, 0.54, 0.45),
                    StudioFrame::Hall => (0.84, 0.66, 0.56),
                    _ => (0.77, 0.86, 0.61),
                };
                let mut body = cub(v(0., h * 0.5, 0.), v(w, h * 0.5, z), 2, stone);
                // Roof is a triangular prism via a MORPHOS box intersected
                // with two sloping planes, not a billboard polygon.
                let rr = sd_round_box(p, v(0., h + 0.25, 0.), v(w + 0.12, 0.25, z + 0.1), 0.035)
                    .max((p.y - h - 0.49 + 0.55 * p.x.abs()) * 0.87);
                if self.0 != StudioFrame::Fort {
                    body = body.union(make(rr, 7, roof));
                    if self.0 == StudioFrame::Hall {
                        body = body.union(cub(
                            v(0.28, h + 0.43, -0.18),
                            v(0.10, 0.19, 0.10),
                            2,
                            stone,
                        ));
                    }
                } else {
                    for x in [-0.72, 0.72] {
                        body = body
                            .union(cub(v(x, 0.51, 0.45), v(0.18, 0.51, 0.18), 2, stone))
                            .union(cub(v(x, 1.03, 0.45), v(0.22, 0.12, 0.22), 2, stone));
                    }
                    for x in [-0.41, 0., 0.41] {
                        body = body.union(cub(v(x, h, 0.54), v(0.12, 0.21, 0.10), 2, stone));
                    }
                }
                let door = sd_round_box(p, v(0., 0.20, z + 0.02), v(0.13, 0.22, 0.11), 0.035);
                body = body.subtract(door);
                body.union(cub(v(0., 0.18, z - 0.11), v(0.12, 0.20, 0.04), 1, timber))
            }
            _ => {
                let (identity, moving) = match self.0 {
                    StudioFrame::HumanStep => (StudioFrame::Human, true),
                    StudioFrame::DwarfStep => (StudioFrame::Dwarf, true),
                    StudioFrame::ElfStep => (StudioFrame::Elf, true),
                    StudioFrame::OrcStep => (StudioFrame::Orc, true),
                    identity => (identity, false),
                };
                let (height, shoulder, cloth) = match identity {
                    StudioFrame::Dwarf => (0.85, 0.28, [1.24, 0.86, 0.52]),
                    StudioFrame::Elf => (1.19, 0.20, [0.72, 1.30, 0.96]),
                    StudioFrame::Orc => (1.10, 0.34, [1.12, 0.67, 0.59]),
                    _ => (1.02, 0.23, [0.72, 0.96, 1.41]),
                };
                let skin = [1.24, 1.04, 0.91];
                let d = |center, rad, mat, tint| make(sd_ellipsoid(p, center, rad), mat, tint);
                let stem = |a, b, r, mat, tint| make(sd_capsule(p, a, b, r), mat, tint);
                let mut person = d(
                    v(0., height * 0.56, 0.),
                    v(shoulder, height * 0.26, 0.14),
                    7,
                    cloth,
                )
                .union(d(v(0., height * 0.95, 0.), v(0.15, 0.17, 0.15), 9, skin));
                if moving {
                    let stride = match identity {
                        StudioFrame::Dwarf => 0.26,
                        StudioFrame::Elf => 0.35,
                        StudioFrame::Orc => 0.31,
                        _ => 0.30,
                    };
                    // One foot remains planted at exactly the rest floor;
                    // its partner lifts through the passing phase. A matched
                    // camera/pivot leaves all world translation to LUMEN.
                    for k in [-1.0_f32, 1.0] {
                        let planted = k < 0.0;
                        let z = -k * stride;
                        let heel_y = if planted { 0.10 } else { 0.19 };
                        let stance = match identity {
                            StudioFrame::Orc => 0.151,
                            StudioFrame::Elf => 0.119,
                            _ => 0.13,
                        };
                        let hip = v(k * 0.09, height * 0.43, 0.0);
                        let knee = v(
                            k * stance * 0.91,
                            height * if planted { 0.245 } else { 0.324 },
                            z * if planted { 0.64 } else { 0.42 } + 0.042,
                        );
                        let boot = v(k * stance, heel_y, z + 0.044);
                        let shin = v(k * stance, heel_y + 0.036, z);
                        let shoulder_joint = v(k * shoulder * 0.72, height * 0.67, 0.0);
                        let elbow = v(k * shoulder * 1.10, height * 0.54, -z * 0.49);
                        let wrist = v(k * shoulder * 1.08, height * 0.46, -z * 0.83);
                        person = person
                            .union(stem(hip, knee, 0.075, 7, timber))
                            .union(stem(knee, shin, 0.067, 7, timber))
                            .union(d(
                                boot,
                                v(0.092, 0.071, if planted { 0.151 } else { 0.121 }),
                                1,
                                timber,
                            ))
                            .union(stem(shoulder_joint, elbow, 0.062, 7, cloth))
                            .union(stem(elbow, wrist, 0.055, 7, cloth))
                            .union(d(wrist, v(0.052, 0.065, 0.057), 9, skin));
                    }
                } else {
                    for k in [-1., 1.] {
                        person = person
                            .union(stem(
                                v(k * 0.09, height * 0.43, 0.0),
                                v(k * 0.13, 0.13, k * 0.09),
                                0.075,
                                7,
                                timber,
                            ))
                            .union(d(
                                v(k * 0.13, 0.10, k * 0.09 + 0.06),
                                v(0.09, 0.07, 0.15),
                                1,
                                timber,
                            ))
                            .union(stem(
                                v(k * shoulder * 0.72, height * 0.67, 0.),
                                v(k * shoulder * 1.30, height * 0.42, 0.04),
                                0.065,
                                7,
                                cloth,
                            ));
                    }
                }
                if identity == StudioFrame::Elf {
                    person =
                        person.union(d(v(0., height * 1.04, 0.), v(0.15, 0.13, 0.15), 7, cloth));
                } else if identity == StudioFrame::Dwarf {
                    person = person.union(d(
                        v(0., height * 0.81, 0.13),
                        v(0.14, 0.17, 0.09),
                        1,
                        timber,
                    ));
                } else if identity == StudioFrame::Orc {
                    person = person.union(cub(
                        v(-0.25, height * 0.70, -0.01),
                        v(0.14, 0.13, 0.13),
                        2,
                        stone,
                    ));
                }
                person
            }
        }
    }
}

fn civic(key: StudioFrame) -> ImageRgba {
    let body = SettlementScene(key);
    let building = matches!(
        key,
        StudioFrame::Hut | StudioFrame::Hall | StudioFrame::Fort
    );
    let (target, span) = if building {
        (Vec3::new(0., 0.60, 0.), 2.42)
    } else {
        (Vec3::new(0., 0.58, 0.), 1.75)
    };
    frame(bake_ortho(&body, &cfg(target + Vec3::new(2.2, 1.9, 4.), target, span)).sprite)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finite_atlas_and_bake_repeatability() {
        let a = StudioAtlas::bake(52).unwrap();
        let b = StudioAtlas::bake(52).unwrap();
        assert_eq!(a.image, b.image);
        assert_eq!(a.manifest, b.manifest);
        let mut unique = std::collections::BTreeSet::new();
        for key in StudioFrame::ALL {
            let [x, y, w, h] = a.rect(key);
            assert!(unique.insert([x, y, w, h]));
            assert!(a.uv(key).into_iter().all(|u| (0.0..=1.0).contains(&u)));
            assert!(a
                .pivot(key)
                .into_iter()
                .all(|c| (0.0..INNER as f32).contains(&c)));
        }
        for (idle, motion) in [
            (StudioFrame::Grazer, StudioFrame::GrazerWalk),
            (StudioFrame::Skimmer, StudioFrame::SkimmerSwim),
            (StudioFrame::Mycelite, StudioFrame::MyceliteWalk),
            StudioFrame::bestiary(Kind::CrystalGrazer),
            StudioFrame::bestiary(Kind::AetherDrift),
            StudioFrame::bestiary(Kind::GloomStalker),
        ] {
            let [x, y, w, h] = a.rect(idle);
            let [xx, yy, _, _] = a.rect(motion);
            assert!(
                (0..w)
                    .any(|u| (0..h)
                        .any(|v| a.image.get(x + u, y + v) != a.image.get(xx + u, yy + v))),
                "{idle:?} bakes the same pixels for idle and motion"
            );
        }
    }

    #[test]
    fn all_six_bestiary_profiles_have_distinct_alpha_silhouettes() {
        let atlas = StudioAtlas::bake(52).unwrap();
        let alpha_mask = |key| {
            let [x, y, w, h] = atlas.rect(key);
            (0..w * h)
                .map(|i| atlas.image.get(x + i % w, y + i / w)[3] > 0)
                .collect::<Vec<_>>()
        };
        let masks = Kind::ALL.map(|k| alpha_mask(StudioFrame::bestiary(k).0));
        for (i, a) in masks.iter().enumerate() {
            for b in &masks[i + 1..] {
                assert!(
                    a.iter().zip(b).filter(|(x, y)| x != y).count() >= 12,
                    "distinct species must not reduce to hue variants"
                );
            }
        }
        for k in [Kind::CrystalGrazer, Kind::AetherDrift, Kind::GloomStalker] {
            let (idle, motion) = StudioFrame::bestiary(k);
            assert_ne!(
                alpha_mask(idle),
                alpha_mask(motion),
                "geometry motion missing for {k:?}"
            );
            assert_eq!(atlas.pivot(idle), atlas.pivot(motion));
        }
    }

    #[test]
    fn sail_and_hull_give_voyage_marker_a_transparent_distinct_profile() {
        let b = boat();
        assert_eq!((b.width, b.height), (INNER, INNER));
        let opaque = |lo, hi| {
            (lo..hi)
                .map(|y| (0..INNER).filter(|&x| b.get(x, y)[3] > 0).count())
                .sum::<usize>()
        };
        assert!(opaque(4, 16) > 12 && opaque(16, 29) > 25);
        assert_eq!(opaque(0, 1) + opaque(INNER - 1, INNER), 0);
        assert_ne!(b, civic(StudioFrame::Hut));
    }

    #[test]
    fn calamity_frames_are_distinct_and_preserve_the_fixed_atlas() {
        let a = StudioAtlas::bake(52).unwrap();
        assert_eq!((a.image.width, a.image.height), (252, 1008));
        let frames = [
            StudioFrame::Cindercoil,
            StudioFrame::Flintskitter,
            StudioFrame::CalamityGlint,
        ];
        for (i, k) in frames.into_iter().enumerate() {
            assert_eq!(a.rect(k), [110 + 36 * i, 182, 32, 32]);
        }
        let mask = |k| {
            let [x, y, w, h] = a.rect(k);
            (0..w * h)
                .map(|i| a.image.get(x + i % w, y + i / w)[3])
                .collect::<Vec<_>>()
        };
        for (i, k) in frames.iter().enumerate() {
            for other in &frames[i + 1..] {
                assert!(
                    mask(*k)
                        .iter()
                        .zip(mask(*other))
                        .filter(|(l, r)| **l != *r)
                        .count()
                        > 64
                );
            }
        }
    }

    #[test]
    fn exotic_pairs_append_without_reindexing_and_have_distinct_silhouettes() {
        let a = StudioAtlas::bake(52).unwrap();
        assert_eq!((a.image.width, a.image.height), (252, 1008));
        assert_eq!(a.rect(StudioFrame::CalamityGlint), [182, 182, 32, 32]);
        let mask = |k| {
            let [x, y, w, h] = a.rect(k);
            (0..w * h)
                .map(|i| a.image.get(x + i % w, y + i / w)[3])
                .collect::<Vec<_>>()
        };
        let mut rests = Vec::new();
        for (i, r) in Recipe::ALL.into_iter().enumerate() {
            let (idle, active) = StudioFrame::exotic(r);
            assert_eq!((idle as usize, active as usize), (36 + 2 * i, 37 + 2 * i));
            let idle_mask = mask(idle);
            assert_ne!(idle_mask, mask(active), "invisible motion for {r:?}");
            assert_eq!(a.pivot(idle), a.pivot(active));
            for prior in &rests {
                assert!(
                    idle_mask.iter().zip(prior).filter(|(l, r)| l != r).count() >= 12,
                    "duplicated outline"
                );
            }
            rests.push(idle_mask);
        }
    }

    #[test]
    fn civic_steps_append_with_same_pivots_and_real_limb_silhouette_changes() {
        let a = StudioAtlas::bake(52).unwrap();
        let image = |key| {
            let [x, y, _, _] = a.rect(key);
            (0..INNER * INNER)
                .map(|i| a.image.get(x + i % INNER, y + i / INNER))
                .collect::<Vec<_>>()
        };
        for (i, idle) in [
            StudioFrame::Human,
            StudioFrame::Dwarf,
            StudioFrame::Elf,
            StudioFrame::Orc,
        ]
        .into_iter()
        .enumerate()
        {
            let step = idle.citizen_motion().unwrap();
            assert_eq!(step as usize, 48 + i);
            assert_eq!(a.rect(step), [2 + 36 * i, 290, 32, 32]);
            assert_eq!(a.pivot(idle), a.pivot(step));
            let original = image(idle);
            let passing = image(step);
            let silhouette_changes = original
                .iter()
                .zip(&passing)
                .filter(|(a, b)| a[3] != b[3])
                .count();
            assert!(silhouette_changes >= 8, "{idle:?} stride not legible");
            // Historical rest slot is still exactly the old civic rig.
            assert_eq!(
                original,
                civic(idle)
                    .data
                    .chunks_exact(4)
                    .map(|p| [p[0], p[1], p[2], p[3]])
                    .collect::<Vec<_>>()
            );
        }
        assert_eq!(
            StudioFrame::Mycelite.citizen_motion(),
            Some(StudioFrame::MyceliteWalk)
        );
        assert_eq!(StudioFrame::Boat.citizen_motion(), None);
    }

    #[test]
    fn detail_appends_distinct_phenotypes_and_preserves_stock_anchors() {
        let atlas = StudioAtlas::bake(9181).unwrap();
        let mask = |key| {
            let [x, y, w, h] = atlas.rect(key);
            (y..y + h)
                .flat_map(|y| (x..x + w).map(move |x| (x, y)))
                .map(|(x, y)| atlas.image.get(x, y)[3] > 0)
                .collect::<Vec<_>>()
        };
        let diff = |a, b| {
            mask(a)
                .into_iter()
                .zip(mask(b))
                .filter(|(a, b)| a != b)
                .count()
        };
        for kind in [Kind::CrystalGrazer, Kind::AetherDrift, Kind::GloomStalker] {
            let a = StudioFrame::detailed_bestiary(kind, 0).unwrap();
            let b = (1..32)
                .find_map(|lineage| {
                    StudioFrame::detailed_bestiary(kind, lineage).filter(|&pair| pair != a)
                })
                .unwrap();
            let base = StudioFrame::bestiary(kind).0;
            for (rest, motion) in [a, b] {
                assert!(rest as usize >= 52 && motion as usize == rest as usize + 1);
                assert_eq!(atlas.pivot(base), atlas.pivot(rest));
                assert_eq!(atlas.pivot(rest), atlas.pivot(motion));
                assert!(diff(base, rest) >= 8);
                assert!(diff(rest, motion) >= 2);
            }
            assert!(
                diff(a.0, b.0) >= 12,
                "{kind:?} pair alpha delta {}",
                diff(a.0, b.0)
            );
        }
        assert!(StudioFrame::detailed_bestiary(Kind::VerdantStag, 1).is_none());
    }

    #[test]
    fn material_palettes_are_opaque_stable_distinct_and_flip_seam_compatible() {
        let ground_keys = &StudioFrame::ALL[..9];
        for seed in [0, 52, 4507, u64::MAX] {
            let frames = ground_keys
                .iter()
                .map(|&k| ground(k, seed))
                .collect::<Vec<_>>();
            for (i, img) in frames.iter().enumerate() {
                assert_eq!(*img, ground(ground_keys[i], seed));
                assert_eq!(img.data.len(), INNER * INNER * 4);
                assert!(img.data.chunks_exact(4).all(|p| p[3] == 255));
                let distinct = img
                    .data
                    .chunks_exact(4)
                    .collect::<std::collections::BTreeSet<_>>();
                assert!(distinct.len() > 12, "material lost all visible relief");
                for p in 0..INNER {
                    let v = INNER - 1;
                    assert_eq!(img.get(0, p), img.get(v, p));
                    assert_eq!(img.get(p, 0), img.get(p, v));
                    assert_eq!(img.get(0, p), img.get(0, v - p));
                    assert_eq!(img.get(p, 0), img.get(v - p, 0));
                }
                for b in &frames[i + 1..] {
                    assert!(
                        img.data
                            .chunks_exact(4)
                            .zip(b.data.chunks_exact(4))
                            .filter(|(p, q)| p[..3] != q[..3])
                            .count()
                            > 800
                    );
                }
            }
        }
        assert_ne!(
            ground(StudioFrame::Woodland, 1),
            ground(StudioFrame::Woodland, 2)
        );
    }

    #[test]
    fn live_terrain_selects_media_without_ignoring_water_and_fire() {
        let mut c = EntropyCell {
            material: EntropyMaterial::Timber,
            ..EntropyCell::default()
        };
        assert_eq!(StudioFrame::terrain(&c), StudioFrame::Woodland);
        c.burning = true;
        assert_eq!(StudioFrame::terrain(&c), StudioFrame::Ash);
        c.water_mu = 32;
        assert_eq!(StudioFrame::terrain(&c), StudioFrame::Shallows);
        c.water_mu = 300;
        assert_eq!(StudioFrame::terrain(&c), StudioFrame::DeepWater);
    }

    #[test]
    fn living_bestiary_frames_have_distinct_silhouettes_motion_and_life_stages() {
        let atlas = StudioAtlas::bake(6209).unwrap();
        assert_eq!(StudioFrame::ALL.len(), 196);
        assert!(atlas.image.width <= 1024 && atlas.image.height <= 1024);
        let mask = |key| {
            let [x, y, w, h] = atlas.rect(key);
            (y..y + h)
                .flat_map(|yy| (x..x + w).map(move |xx| (xx, yy)))
                .map(|(xx, yy)| atlas.image.get(xx, yy)[3] > 0)
                .collect::<Vec<_>>()
        };
        let rgba = |key| {
            let [x, y, w, h] = atlas.rect(key);
            (y..y + h)
                .flat_map(|yy| (x..x + w).map(move |xx| (xx, yy)))
                .map(|(xx, yy)| atlas.image.get(xx, yy))
                .collect::<Vec<_>>()
        };
        let alpha_diff = |a, b| {
            mask(a)
                .into_iter()
                .zip(mask(b))
                .filter(|(p, q)| p != q)
                .count()
        };
        let pixel_diff = |a, b| {
            rgba(a)
                .into_iter()
                .zip(rgba(b))
                .filter(|(p, q)| p != q)
                .count()
        };

        let stag_adult =
            StudioFrame::living_bestiary(Kind::VerdantStag, DevelopmentalStage::MatureAdult)
                .unwrap();
        let stag_young =
            StudioFrame::living_bestiary(Kind::VerdantStag, DevelopmentalStage::Juvenile).unwrap();
        let shoal_adult =
            StudioFrame::living_bestiary(Kind::AbyssShoal, DevelopmentalStage::MatureAdult)
                .unwrap();
        let shoal_young =
            StudioFrame::living_bestiary(Kind::AbyssShoal, DevelopmentalStage::Juvenile).unwrap();
        let crystal_adult =
            StudioFrame::living_bestiary(Kind::CrystalGrazer, DevelopmentalStage::MatureAdult)
                .unwrap();
        let crystal_young =
            StudioFrame::living_bestiary(Kind::CrystalGrazer, DevelopmentalStage::Juvenile)
                .unwrap();
        let cinder_adult =
            StudioFrame::living_exotic(Recipe::CinderShell, DevelopmentalStage::MatureAdult)
                .unwrap();
        let cinder_elder =
            StudioFrame::living_exotic(Recipe::CinderShell, DevelopmentalStage::Elder).unwrap();

        let all_sets = [
            ("stag_adult", stag_adult),
            ("stag_young", stag_young),
            ("shoal_adult", shoal_adult),
            ("shoal_young", shoal_young),
            ("crystal_adult", crystal_adult),
            ("crystal_young", crystal_young),
            ("cinder_adult", cinder_adult),
            ("cinder_elder", cinder_elder),
        ];
        for (name, set) in all_sets {
            let pivot = atlas.pivot(set.idle_a);
            assert_eq!(atlas.pivot(set.idle_b), pivot, "{name} idle_b pivot");
            assert_eq!(atlas.pivot(set.move_a), pivot, "{name} move_a pivot");
            assert_eq!(atlas.pivot(set.move_b), pivot, "{name} move_b pivot");
            assert!(
                pixel_diff(set.idle_a, set.idle_b) >= 4,
                "{name} idle frames identical"
            );
            assert!(
                alpha_diff(set.move_a, set.move_b) >= 4 || pixel_diff(set.move_a, set.move_b) >= 8,
                "{name} locomotion frames lack articulation"
            );
            assert!(
                pixel_diff(set.idle_a, set.move_a) >= 8,
                "{name} move_a equals idle_a"
            );
        }

        // Cross-family silhouette contrast (never palette swaps).
        let adults = [
            ("stag", stag_adult.idle_a),
            ("shoal", shoal_adult.idle_a),
            ("crystal", crystal_adult.idle_a),
            ("cinder", cinder_adult.idle_a),
        ];
        for i in 0..adults.len() {
            for j in i + 1..adults.len() {
                let d = alpha_diff(adults[i].1, adults[j].1);
                assert!(
                    d >= 40,
                    "{} vs {} silhouette diff too small: {d}",
                    adults[i].0,
                    adults[j].0
                );
            }
        }

        // Distinct life-stage silhouettes within every family.
        for (name, a, b) in [
            ("stag", stag_adult.idle_a, stag_young.idle_a),
            ("shoal", shoal_adult.idle_a, shoal_young.idle_a),
            ("crystal", crystal_adult.idle_a, crystal_young.idle_a),
            ("cinder", cinder_adult.idle_a, cinder_elder.idle_a),
        ] {
            let d = alpha_diff(a, b);
            assert!(d >= 20, "{name} life-stage silhouette diff too small: {d}");
        }
    }
}
