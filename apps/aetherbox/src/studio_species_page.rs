//! Bounded offline page of representative ETHELIA archetypes. The sprites
//! are not exact renders of arbitrary player-authored or edited genomes.
use crate::specimen_studio::{author, catalogue, CatalogEntry, CATALOGUE_SIZE};
use eidolith_ethelia::{
    anatomy::{build_organism_sdf, OrganismSdf},
    blueprint::DevelopmentalStage,
    chroma_bio::{bake_creature_ortho, generate_bio_palette},
    locomotion::{evaluate_creature_pose, CreatureClip},
    taxonomy::{BodyPlan, KingdomId},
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
pub const PACKED_FRAME_COUNT: usize = FRAME_COUNT + 1;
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
    rooted_pivot: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageError {
    Authoring(CatalogEntry),
    Frame(CatalogEntry, SpeciesPose),
    RootedBotanicalFrame,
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
        let mut frames = Vec::with_capacity(PACKED_FRAME_COUNT);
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
        let (rooted, rooted_pivot) = rooted_botanical()?;
        frames.push(rooted);
        let (mut image, _) = pack_atlas(&frames, COLUMNS, GUTTER);
        if image.width != PAGE_SIDE || image.height > PAGE_SIDE {
            return Err(PageError::Layout);
        }
        // Stock packer leaves whole unused rows out; selector 4 accepts
        // exactly 512x512. Add transparent bottom rows without a copy.
        image.data.resize(PAGE_SIDE * PAGE_SIDE * 4, 0);
        image.height = PAGE_SIDE;
        let mut pack_architecture =
            |art: ImageRgba, [x, y, w, h]: [usize; 4]| -> Result<(), PageError> {
                if (w, h) != (CONTENT, CONTENT)
                    || x < GUTTER
                    || y < GUTTER
                    || x + w + GUTTER > PAGE_SIDE
                    || y + h + GUTTER > PAGE_SIDE
                {
                    return Err(PageError::Layout);
                }
                for sy in 0..SLOT {
                    for sx in 0..SLOT {
                        let pixel = art.get(
                            sx.saturating_sub(GUTTER).min(CONTENT - 1),
                            sy.saturating_sub(GUTTER).min(CONTENT - 1),
                        );
                        image.set(x - GUTTER + sx, y - GUTTER + sy, pixel);
                    }
                }
                Ok(())
            };
        use crate::settlement_architecture as arch;
        for culture in arch::CULTURES {
            for tier in arch::Tier::ALL {
                pack_architecture(arch::bake(culture, tier), arch::rect(culture, tier))?;
            }
            pack_architecture(arch::bake_annex(culture), arch::annex_rect(culture))?;
        }
        Ok(Self {
            image,
            pivots,
            rooted_pivot,
        })
    }

    /// Separate native Dormant woodland Botanical projection, positioned
    /// after all immutable Mature gallery archetype frames.
    pub fn rooted_botanical_frame(&self) -> Option<FrameRef> {
        let i = FRAME_COUNT;
        let x = i % COLUMNS * SLOT + GUTTER;
        let y = i / COLUMNS * SLOT + GUTTER;
        if x + CONTENT > self.image.width || y + CONTENT > self.image.height {
            return None;
        }
        Some(FrameRef {
            rect: [x, y, CONTENT, CONTENT],
            pivot_px: self.rooted_pivot,
            duration_ms: CreatureClip::Rest.frame_duration_ms(),
        })
    }

    pub fn architecture_frame(
        &self,
        culture: crate::civilizations::Culture,
        tier: crate::settlement_architecture::Tier,
    ) -> FrameRef {
        FrameRef {
            rect: crate::settlement_architecture::rect(culture, tier),
            pivot_px: crate::settlement_architecture::PIVOT,
            duration_ms: 0,
        }
    }

    pub fn architecture_annex(&self, culture: crate::civilizations::Culture) -> FrameRef {
        FrameRef {
            rect: crate::settlement_architecture::annex_rect(culture),
            pivot_px: crate::settlement_architecture::PIVOT,
            duration_ms: 0,
        }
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

fn rooted_botanical() -> Result<(AtlasFrame, [f32; 2]), PageError> {
    let entry = CatalogEntry {
        kingdom: KingdomId::VerdantWoodlands,
        plan: BodyPlan::BotanicalAmbulatory,
    };
    let specimen = author(AUTHOR_SEED, 0, entry, DevelopmentalStage::Dormant)
        .map_err(|_| PageError::Authoring(entry))?;
    let org = &specimen.organism;
    let palette = generate_bio_palette(
        entry.kingdom,
        org.hue_primary_deg,
        org.hue_accent_deg,
        org.blueprint.affliction.as_ref(),
    );
    let clip = CreatureClip::Rest;
    let posed = evaluate_creature_pose(org, clip, 0);
    let scene = build_organism_sdf(org, &palette, &posed.hints, YAW, posed.root_world_x);
    let (cfg, pivot_px) = camera(std::slice::from_ref(&scene));
    let image = bake_creature_ortho(&scene, &cfg, &palette).sprite;
    if !clean_content(&image) {
        return Err(PageError::RootedBotanicalFrame);
    }
    Ok((
        AtlasFrame {
            name: format!("{}_dormant_rest_0", org.blueprint.names.species_code),
            clip: clip.name().into(),
            frame_index: 0,
            facing: "east",
            rect: [0, 0, CONTENT, CONTENT],
            pivot_px,
            duration_ms: clip.frame_duration_ms(),
            anchors: vec![("world_origin", pivot_px)],
            image,
        },
        pivot_px,
    ))
}

fn camera(scenes: &[OrganismSdf]) -> (BakeConfig, [f32; 2]) {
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

    #[test]
    fn native_archetype_page_has_exact_layout_margins_motion_and_repeatability() {
        let first = SpeciesPage::bake().unwrap();
        let second = SpeciesPage::bake().unwrap();
        assert_eq!((first.image.width, first.image.height), (512, 512));
        assert_eq!(first.image.data.len(), 512 * 512 * 4);
        assert_eq!(first.image.data, second.image.data);
        assert_eq!(first.pivots, second.pivots);
        assert_eq!(first.rooted_pivot, second.rooted_pivot);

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
        let rooted = first.rooted_botanical_frame().unwrap();
        assert_eq!(rooted.rect, [386, 386, 28, 28]);
        assert_eq!(rooted.duration_ms, CreatureClip::Rest.frame_duration_ms());
        let mature = first
            .frame(
                CatalogEntry {
                    kingdom: KingdomId::VerdantWoodlands,
                    plan: BodyPlan::BotanicalAmbulatory,
                },
                SpeciesPose::IdleA,
            )
            .unwrap();
        let alpha_mask = |f: FrameRef| {
            let [x, y, w, h] = f.rect;
            (0..h)
                .flat_map(|row| (0..w).map(move |col| (x + col, y + row)))
                .map(|(px, py)| first.image.get(px, py)[3])
                .collect::<Vec<_>>()
        };
        let dormant_mask = alpha_mask(rooted);
        assert!(dormant_mask.iter().filter(|&&alpha| alpha > 128).count() >= 8);
        assert_ne!(dormant_mask, alpha_mask(mature));
        let arch_first = crate::settlement_architecture::FIRST_SLOT;
        for culture in crate::settlement_architecture::CULTURES {
            for tier in crate::settlement_architecture::Tier::ALL {
                let art = first.architecture_frame(culture, tier);
                let exact = crate::settlement_architecture::bake(culture, tier);
                let [x, y, w, h] = art.rect;
                for yy in 0..h {
                    for xx in 0..w {
                        assert_eq!(first.image.get(x + xx, y + yy), exact.get(xx, yy));
                    }
                }
            }
        }
        for culture in crate::settlement_architecture::CULTURES {
            let f = first.architecture_annex(culture);
            let exact = crate::settlement_architecture::bake_annex(culture);
            let [x, y, w, h] = f.rect;
            assert_eq!(f.pivot_px, crate::settlement_architecture::PIVOT);
            for yy in y - GUTTER..y + h + GUTTER {
                for xx in x - GUTTER..x + w + GUTTER {
                    assert_eq!(
                        first.image.get(xx, yy),
                        exact.get(xx.clamp(x, x + w - 1) - x, yy.clamp(y, y + h - 1) - y)
                    );
                }
            }
        }
        for i in (PACKED_FRAME_COUNT..COLUMNS * COLUMNS)
            .filter(|i| !(arch_first..arch_first + 4 * crate::settlement_architecture::CULTURES.len()).contains(i))
        {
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
