//! Portable Creature Packages (`ethelia.creature_package.v1`) and
//! high-efficiency Shared Species Template runtime variation.

use crate::anatomy::build_organism_sdf;
use crate::blueprint::ExpressedOrganism;
use crate::chroma_bio::{bake_creature_ortho, generate_bio_palette, oklch_to_srgb_u8};
use crate::locomotion::{evaluate_creature_pose, export_creature_contacts_json, CreatureClip};
use crate::png_fast::write_png_compressed;
use eidolith_prometheus::iconograph::{pack_atlas, AtlasFrame, BakeConfig};
use eidolith_prometheus::math::{oklab_dist_sq, sha256_hex, srgb_u8_to_oklab, Mat3, Vec3};
use eidolith_prometheus::morphos::extract_isosurface;
use eidolith_prometheus::png::ImageRgba;
use std::fs;
use std::io;
use std::path::Path;

/// Quality/size tier for offline creature package baking.
#[derive(Clone, Copy, Debug)]
pub enum BakeTier {
    MobileCompact,
    Standard,
    Showcase,
}

impl BakeTier {
    pub const fn frame_size(self) -> usize {
        match self {
            Self::MobileCompact => 40,
            Self::Standard => 48,
            Self::Showcase => 64,
        }
    }

    pub const fn supersample(self) -> usize {
        match self {
            Self::MobileCompact => 1,
            Self::Standard => 1,
            Self::Showcase => 2,
        }
    }
}

/// Summary of an exported portable creature package.
#[derive(Clone, Debug)]
pub struct PackageSummary {
    pub species_code: String,
    pub frame_count: usize,
    pub atlas_size: [usize; 2],
    pub mesh_triangles: usize,
    pub manifest_sha256: String,
    pub manifest_json: String,
}

/// Bake a complete versioned `ethelia.creature_package.v1` directory bundle.
pub fn bake_portable_creature_package(
    org: &ExpressedOrganism,
    out_dir: &Path,
    tier: BakeTier,
) -> io::Result<PackageSummary> {
    fs::create_dir_all(out_dir)?;
    let pal = generate_bio_palette(
        org.blueprint.kingdom,
        org.hue_primary_deg,
        org.hue_accent_deg,
        org.blueprint.affliction.as_ref(),
    );
    let size = tier.frame_size();
    let ss = tier.supersample();

    let rest_pose = evaluate_creature_pose(org, CreatureClip::Idle, 0);
    let rest_sdf = build_organism_sdf(org, &pal, &rest_pose.hints, -0.35, rest_pose.root_world_x);
    let (eye, target, span) = rest_sdf.auto_camera(0.24);
    let cfg_on = BakeConfig {
        width: size,
        height: size,
        supersample: ss,
        eye,
        target,
        world_width: span,
        world_height: span,
        glow_enabled: true,
        ..BakeConfig::default()
    };
    let cfg_off = BakeConfig { glow_enabled: false, ..cfg_on.clone() };

    let mut frames = Vec::new();
    let basis = Mat3::look_at(eye, target, Vec3::Y);
    for &clip in &[CreatureClip::Idle, CreatureClip::Walk, CreatureClip::Curious] {
        for fi in 0..clip.frame_count() {
            let p = evaluate_creature_pose(org, clip, fi);
            let sdf = build_organism_sdf(org, &pal, &p.hints, -0.30, p.root_world_x);
            let out = bake_creature_ortho(&sdf, &cfg_on, &pal);
            let center_rel = (sdf.bmin + sdf.bmax) * 0.5 - target;
            let sx = (center_rel.dot(basis.right) / span + 0.5) * size as f32;
            let sy = (0.5 - center_rel.dot(basis.up) / span) * size as f32;
            frames.push(AtlasFrame {
                name: format!("{}_{}_{:02}", org.blueprint.names.species_code.to_lowercase(), clip.name(), fi),
                clip: clip.name().to_string(),
                frame_index: fi,
                facing: "east",
                rect: [0, 0, size, size],
                pivot_px: [sx, size as f32 * 0.88],
                duration_ms: clip.frame_duration_ms(),
                anchors: vec![("center_mass", [sx, sy])],
                image: out.sprite,
            });
        }
    }

    let (atlas, atlas_manifest) = pack_atlas(&frames, 8, 2);
    write_png_compressed(&atlas, &out_dir.join("atlas.png"))?;
    let glow_off = bake_creature_ortho(&rest_sdf, &cfg_off, &pal).sprite;
    write_png_compressed(&glow_off, &out_dir.join("glow_off_preview.png"))?;

    // Surface-nets 3D reference mesh (.obj)
    let mesh = extract_isosurface(&rest_sdf, rest_sdf.bmin - Vec3::splat(0.12), rest_sdf.bmax + Vec3::splat(0.12), 18);
    mesh.write_obj(&out_dir.join("geometry.obj"), &org.blueprint.names.species_code)?;

    let contacts = export_creature_contacts_json(org, CreatureClip::Walk, size as f32 / span);
    fs::write(out_dir.join("contacts.json"), &contacts)?;
    fs::write(out_dir.join("blueprint.json"), org.blueprint.to_json())?;

    let sha = sha256_hex(atlas_manifest.as_bytes());
    let manifest = format!(
        "{{\n  \"schema\": \"ethelia.creature_package.v1\",\n  \"generator\": \"{}\",\n  \"species_code\": \"{}\",\n  \"binomial_name\": \"{}\",\n  \"common_name\": \"{}\",\n  \"kingdom\": \"{}\",\n  \"bauplan\": \"{}\",\n  \"locomotion\": \"{}\",\n  \"diet\": \"{}\",\n  \"atlas_size\": [{}, {}],\n  \"frame_count\": {},\n  \"mesh_vertices\": {},\n  \"mesh_triangles\": {},\n  \"collision_radius_m\": {:.3},\n  \"mass_kg\": {:.2},\n  \"stride_freq_hz\": {:.3},\n  \"manifest_sha256\": \"{}\",\n  \"atlas_manifest\": {}\n}}\n",
        crate::ETHELIA_VERSION,
        org.blueprint.names.species_code,
        org.blueprint.names.binomial_name,
        org.blueprint.names.common_name,
        org.blueprint.kingdom.name(),
        org.blueprint.plan.name(),
        org.locomotion.name(),
        org.diet.name(),
        atlas.width,
        atlas.height,
        frames.len(),
        mesh.vertices.len(),
        mesh.indices.len(),
        ((rest_sdf.bmax.x - rest_sdf.bmin.x) * 0.45).max(0.15),
        org.mass_kg,
        org.stride_freq_hz,
        sha,
        atlas_manifest
    );
    fs::write(out_dir.join("package_manifest.json"), &manifest)?;

    Ok(PackageSummary {
        species_code: org.blueprint.names.species_code.clone(),
        frame_count: frames.len(),
        atlas_size: [atlas.width, atlas.height],
        mesh_triangles: mesh.indices.len(),
        manifest_sha256: sha,
        manifest_json: manifest,
    })
}

/// Shared runtime species template permitting rapid O(W*H) individual re-expression
/// without re-running offline 3D SDF raymarching.
#[derive(Clone, Debug)]
pub struct SharedSpeciesTemplate {
    pub species_code: String,
    pub base_sprite: ImageRgba,
    pub base_primary_labs: Vec<[f32; 3]>,
}

impl SharedSpeciesTemplate {
    pub fn from_baked(species_code: String, sprite: ImageRgba, base_hue_deg: f32) -> Self {
        let ramp = (0..5)
            .map(|i| {
                let l = 0.24 + i as f32 * 0.14;
                srgb_u8_to_oklab(oklch_to_srgb_u8(l, 0.14, base_hue_deg))
            })
            .collect();
        Self { species_code, base_sprite: sprite, base_primary_labs: ramp }
    }

    /// Generate an individual variant via perceptual OKLab palette remapping (zero raymarching).
    pub fn instantiate_variant(&self, target_hue_deg: f32, glow_boost: f32) -> ImageRgba {
        let mut out = self.base_sprite.clone();
        let target_ramp: [[u8; 3]; 5] = [
            oklch_to_srgb_u8(0.24, 0.14, target_hue_deg),
            oklch_to_srgb_u8(0.38, 0.16, target_hue_deg),
            oklch_to_srgb_u8(0.52, 0.16, target_hue_deg),
            oklch_to_srgb_u8(0.66, 0.15, target_hue_deg),
            oklch_to_srgb_u8(0.80, 0.12, target_hue_deg),
        ];
        for y in 0..out.height {
            for x in 0..out.width {
                let px = out.get(x, y);
                if px[3] == 0 {
                    continue;
                }
                let lab = srgb_u8_to_oklab([px[0], px[1], px[2]]);
                let mut best_i = 0usize;
                let mut best_d = f32::INFINITY;
                for (i, &rl) in self.base_primary_labs.iter().enumerate() {
                    let d = oklab_dist_sq(lab, rl);
                    if d < best_d {
                        best_d = d;
                        best_i = i;
                    }
                }
                if best_d < 0.028 {
                    let tc = target_ramp[best_i];
                    let g = 1.0 + glow_boost * 0.18;
                    out.set(
                        x,
                        y,
                        [
                            (f32::from(tc[0]) * g).min(255.0) as u8,
                            (f32::from(tc[1]) * g).min(255.0) as u8,
                            (f32::from(tc[2]) * g).min(255.0) as u8,
                            255,
                        ],
                    );
                }
            }
        }
        out
    }
}
