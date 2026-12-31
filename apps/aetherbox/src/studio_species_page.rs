//! Bounded offline page of representative ETHELIA archetypes. The sprites
//! are not exact renders of arbitrary player-authored or edited genomes.
use crate::specimen_studio::{author, catalogue, CatalogEntry, CATALOGUE_SIZE};
use eidolith_ethelia::{
    anatomy::{build_organism_sdf, OrganismSdf},
    blueprint::DevelopmentalStage,
    chroma_bio::{bake_creature_ortho, generate_bio_palette},
    locomotion::{evaluate_creature_pose, CreatureClip},
};
use eidolith_prometheus::{
    iconograph::{pack_atlas, AtlasFrame, BakeConfig},
    math::{Mat3, Quat, Vec3},
    png::ImageRgba,
};

pub const PAGE_SIDE: usize = 512;
pub const TEX_SELECTOR: u8 = 4;
pub const SLOT: usize = 32;
pub const GUTTER: usize = 2;
pub const CONTENT: usize = SLOT - 2 * GUTTER;
pub const COLUMNS: usize = PAGE_SIDE / SLOT;
pub const FRAME_COUNT: usize = CATALOGUE_SIZE * 4;
const AUTHOR_SEED: u64 = 0xd4c0_2f7a_39a1_182b;
const YAW: f32 = -0.32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum SpeciesPose {
    IdleA,
    IdleB,
    WalkA,
    WalkB,
}

impl SpeciesPose {
    pub const ALL: [Self; 4] = [Self::IdleA, Self::IdleB, Self::WalkA, Self::WalkB];

    pub const fn engine_pose(self) -> (CreatureClip, usize) {
        match self {
            Self::IdleA => (CreatureClip::Idle, 0),
            Self::IdleB => (CreatureClip::Idle, 2),
            Self::WalkA => (CreatureClip::Walk, 1),
            Self::WalkB => (CreatureClip::Walk, 5),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameRef {
    /// Top-left inner texture rect, excluding the two-pixel gutter.
    pub rect: [usize; 4],
    /// Projected shared floor origin within the inner texture rect.
    pub pivot_px: [f32; 2],
    pub duration_ms: u32,
}

impl FrameRef {
    pub fn uv(self) -> [f32; 4] {
        let [x, y, w, h] = self.rect;
        [x, y, x + w, y + h].map(|v| v as f32 / PAGE_SIDE as f32)
    }
}

#[derive(Debug)]
pub struct SpeciesPage {
    pub image: ImageRgba,
    pivots: [[f32; 2]; CATALOGUE_SIZE],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageError {
    Authoring(CatalogEntry),
    Frame(CatalogEntry, SpeciesPose),
    Layout,
}

impl std::fmt::Display for PageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for PageError {}

impl SpeciesPage {
    /// One canonical fixed-seed 1 MiB RGBA page. Boot/packaging work only,
    /// not appropriate inside a game render or simulation tick.
    pub fn bake() -> Result<Self, PageError> {
        let mut frames = Vec::with_capacity(FRAME_COUNT);
        let mut pivots = [[0.0; 2]; CATALOGUE_SIZE];
        for (index, entry) in catalogue().enumerate() {
            let pivot = pivots.get_mut(index).ok_or(PageError::Layout)?;
            let specimen = author(AUTHOR_SEED, 0, entry, DevelopmentalStage::MatureAdult)
                .map_err(|_| PageError::Authoring(entry))?;
            let org = &specimen.organism;
            let palette = generate_bio_palette(
                entry.kingdom,
                org.hue_primary_deg,
                org.hue_accent_deg,
                org.blueprint.affliction.as_ref(),
            );
            let scenes = SpeciesPose::ALL.map(|pose| {
                let (clip, sample) = pose.engine_pose();
                let posed = evaluate_creature_pose(org, clip, sample);
                // LUMEN owns actor translation. Bake away engine root
                // progression, retaining only actual articulation and bob.
                build_organism_sdf(org, &palette, &posed.hints, YAW, posed.root_world_x)
            });
            let (config, projected_origin) = camera(&scenes);
            *pivot = projected_origin;
            for (pose, scene) in SpeciesPose::ALL.into_iter().zip(&scenes) {
                let (clip, sample) = pose.engine_pose();
                let image = bake_creature_ortho(scene, &config, &palette).sprite;
                if !clean_content(&image) {
                    return Err(PageError::Frame(entry, pose));
                }
                frames.push(AtlasFrame {
                    name: format!(
                        "{}_{}_{sample}",
                        org.blueprint.names.species_code,
                        clip.name()
                    ),
                    clip: clip.name().into(),
                    frame_index: sample,
                    facing: "east",
                    rect: [0, 0, CONTENT, CONTENT],
                    pivot_px: *pivot,
                    duration_ms: clip.frame_duration_ms(),
                    anchors: vec![("world_origin", *pivot)],
                    image,
                });
            }
        }
        if frames.len() != FRAME_COUNT {
            return Err(PageError::Layout);
        }
        let (mut image, _) = pack_atlas(&frames, COLUMNS, GUTTER);
        if image.width != PAGE_SIDE || image.height > PAGE_SIDE {
            return Err(PageError::Layout);
        }
        // Stock packer leaves whole unused rows out; selector 4 accepts
        // exactly 512x512. Add transparent bottom rows without a copy.
        image.data.resize(PAGE_SIDE * PAGE_SIDE * 4, 0);
        image.height = PAGE_SIDE;
        Ok(Self { image, pivots })
    }

    pub fn frame(&self, entry: CatalogEntry, pose: SpeciesPose) -> Option<FrameRef> {
        let index = catalogue().position(|e| e == entry)?;
        let i = index * SpeciesPose::ALL.len() + pose as usize;
        let [x, y] = [i % COLUMNS * SLOT + GUTTER, i / COLUMNS * SLOT + GUTTER];
        Some(FrameRef {
            rect: [x, y, CONTENT, CONTENT],
            pivot_px: *self.pivots.get(index)?,
            duration_ms: pose.engine_pose().0.frame_duration_ms(),
        })
    }
}

fn camera(scenes: &[OrganismSdf; 4]) -> (BakeConfig, [f32; 2]) {
    let mut lo = [0.0f32; 2];
    let mut hi = [0.0f32; 2];
    let basis = Mat3::look_at(Vec3::new(0., 1.35, 5.), Vec3::ZERO, Vec3::Y);
    let orient = Quat::from_axis_angle(Vec3::Y, YAW);
    // Orthogonal projection of every pose's conservatively bounded
    // anatomy. Account for yaw and root recentring before projection.
    for scene in scenes {
        for x in [scene.bmin.x, scene.bmax.x] {
            for y in [scene.bmin.y, scene.bmax.y] {
                for z in [scene.bmin.z, scene.bmax.z] {
                    let corner = orient.rotate_vec(Vec3::new(x - scene.recenter_x, y, z));
                    let projected = [corner.dot(basis.right), corner.dot(basis.up)];
                    for i in 0..2 {
                        lo[i] = lo[i].min(projected[i]);
                        hi[i] = hi[i].max(projected[i]);
                    }
                }
            }
        }
    }
    let center = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
    let target = basis.right * center[0] + basis.up * center[1];
    let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(0.6) * 1.18;
    let pivot = [
        (0.5 - center[0] / span) * CONTENT as f32,
        (0.5 + center[1] / span) * CONTENT as f32,
    ];
    (
        BakeConfig {
            width: CONTENT,
            height: CONTENT,
            supersample: 1,
            eye: target - basis.forward * (span * 2.2),
            target,
            world_width: span,
            world_height: span,
            ..BakeConfig::default()
        },
        pivot,
    )
}

fn clean_content(sprite: &ImageRgba) -> bool {
    sprite.width == CONTENT
        && sprite.height == CONTENT
        && sprite.data.len() == CONTENT * CONTENT * 4
        && sprite.data.chunks_exact(4).filter(|px| px[3] > 128).count() >= 8
        && (0..CONTENT).all(|i| {
            sprite.get(i, 0)[3] == 0
                && sprite.get(i, CONTENT - 1)[3] == 0
                && sprite.get(0, i)[3] == 0
                && sprite.get(CONTENT - 1, i)[3] == 0
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use eidolith_ethelia::taxonomy::{BodyPlan, KingdomId};

    #[test]
    fn native_archetype_page_has_exact_layout_margins_motion_and_repeatability() {
        let first = SpeciesPage::bake().unwrap();
        let second = SpeciesPage::bake().unwrap();
        assert_eq!((first.image.width, first.image.height), (512, 512));
        assert_eq!(first.image.data.len(), 512 * 512 * 4);
        assert_eq!(first.image.data, second.image.data);
        assert_eq!(first.pivots, second.pivots);

        let mut motion_pairs = 0;
        for (index, entry) in catalogue().enumerate() {
            let idle = first.frame(entry, SpeciesPose::IdleA).unwrap();
            let mut samples = Vec::new();
            for pose in SpeciesPose::ALL {
                let r = first.frame(entry, pose).unwrap();
                assert_eq!(r.pivot_px, idle.pivot_px);
                assert!(r
                    .pivot_px
                    .iter()
                    .all(|v| (0.0..=CONTENT as f32).contains(v)));
                let i = index * 4 + pose as usize;
                let [x, y, w, h] = r.rect;
                assert_eq!(r.rect, [i % 16 * 32 + 2, i / 16 * 32 + 2, 28, 28]);
                let mut pixels = Vec::new();
                for py in y - GUTTER..y + h + GUTTER {
                    for px in x - GUTTER..x + w + GUTTER {
                        let p = first.image.get(px, py);
                        if (x..x + w).contains(&px) && (y..y + h).contains(&py) {
                            pixels.push(p);
                        } else {
                            // Transparent content border extrudes without
                            // color/alpha bleed between archetypes.
                            assert_eq!(p[3], 0);
                        }
                    }
                }
                assert!(pixels.iter().filter(|p| p[3] > 128).count() >= 8);
                samples.push(pixels);
            }
            if samples[2] != samples[3] {
                motion_pairs += 1;
            }
            if matches!(
                (entry.kingdom, entry.plan),
                (KingdomId::VerdantWoodlands, BodyPlan::CervidQuadruped)
                    | (KingdomId::OceanicAbyssal, BodyPlan::AquaticPelagic)
                    | (KingdomId::ColossalLegendary, BodyPlan::ColossalBehemoth)
            ) {
                assert_ne!(samples[2], samples[3], "{entry:?}");
            }
        }
        assert!(motion_pairs >= 40, "distinct walk pairs: {motion_pairs}");
        for i in FRAME_COUNT..COLUMNS * COLUMNS {
            let x = i % COLUMNS * SLOT;
            let y = i / COLUMNS * SLOT;
            for py in y..y + SLOT {
                for px in x..x + SLOT {
                    assert_eq!(first.image.get(px, py), [0; 4]);
                }
            }
        }
        assert!(first
            .frame(
                CatalogEntry {
                    kingdom: KingdomId::VerdantWoodlands,
                    plan: BodyPlan::AquaticPelagic
                },
                SpeciesPose::IdleA
            )
            .is_none());
    }
}
