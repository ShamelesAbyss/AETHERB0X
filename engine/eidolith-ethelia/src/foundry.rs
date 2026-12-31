//! Portable Creature Packages (`ethelia.creature_package.v1`), independent
//! package verification (`validate_portable_package`), and high-efficiency
//! Shared Species Template runtime variation.

use crate::anatomy::build_organism_sdf;
use crate::blueprint::{CreatureBlueprint, ExpressedOrganism};
use crate::chroma_bio::{bake_creature_ortho, generate_bio_palette, oklch_to_srgb_u8};
use crate::error::EtheliaError;
use crate::locomotion::{evaluate_creature_pose, export_creature_contacts_json, CreatureClip};
use crate::png_fast::{decode_rgba_png, encode_rgba_png_compressed};
use eidolith_prometheus::iconograph::{pack_atlas, AtlasFrame, BakeConfig};
use eidolith_prometheus::math::{oklab_dist_sq, sha256_hex, srgb_u8_to_oklab, Mat3, Vec3};
use eidolith_prometheus::morphos::extract_isosurface;
use eidolith_prometheus::png::ImageRgba;
use std::fs;
use std::io;
use std::path::Path;

/// Maximum allowed individual file size when validating a portable creature package.
pub const MAX_PACKAGE_FILE_BYTES: usize = 16 * 1024 * 1024;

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

/// Verified diagnostics returned by [`validate_portable_package`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageValidationReport {
    pub species_code: String,
    pub atlas_size: [usize; 2],
    pub glow_off_size: [usize; 2],
    pub opaque_atlas_pixels: usize,
    pub mesh_vertices: usize,
    pub mesh_faces: usize,
    pub verified_files: usize,
    pub manifest_sha256: String,
}

/// Bake a complete versioned `ethelia.creature_package.v1` directory bundle,
/// including lossless `blueprint.eth1` and per-file SHA-256 digests.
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
    let atlas_bytes = encode_rgba_png_compressed(&atlas);
    fs::write(out_dir.join("atlas.png"), &atlas_bytes)?;

    let glow_off = bake_creature_ortho(&rest_sdf, &cfg_off, &pal).sprite;
    let glow_off_bytes = encode_rgba_png_compressed(&glow_off);
    fs::write(out_dir.join("glow_off_preview.png"), &glow_off_bytes)?;

    let mesh = extract_isosurface(
        &rest_sdf,
        rest_sdf.bmin - Vec3::splat(0.12),
        rest_sdf.bmax + Vec3::splat(0.12),
        18,
    );
    let obj_str = mesh.to_obj(&org.blueprint.names.species_code);
    fs::write(out_dir.join("geometry.obj"), obj_str.as_bytes())?;

    let contacts = export_creature_contacts_json(org, CreatureClip::Walk, size as f32 / span);
    fs::write(out_dir.join("contacts.json"), contacts.as_bytes())?;

    let bp_json = org.blueprint.to_json();
    fs::write(out_dir.join("blueprint.json"), bp_json.as_bytes())?;

    let bp_eth1 = org.blueprint.to_compact_bytes();
    fs::write(out_dir.join("blueprint.eth1"), &bp_eth1)?;

    let sha = sha256_hex(atlas_manifest.as_bytes());
    let manifest = format!(
        "{{\n  \"schema\": \"ethelia.creature_package.v1\",\n  \"generator\": \"{}\",\n  \"species_code\": \"{}\",\n  \"binomial_name\": \"{}\",\n  \"common_name\": \"{}\",\n  \"kingdom\": \"{}\",\n  \"bauplan\": \"{}\",\n  \"locomotion\": \"{}\",\n  \"diet\": \"{}\",\n  \"atlas_size\": [{}, {}],\n  \"frame_count\": {},\n  \"mesh_vertices\": {},\n  \"mesh_triangles\": {},\n  \"collision_radius_m\": {:.3},\n  \"mass_kg\": {:.2},\n  \"stride_freq_hz\": {:.3},\n  \"manifest_sha256\": \"{}\",\n  \"files_sha256\": {{\n    \"atlas.png\": \"{}\",\n    \"glow_off_preview.png\": \"{}\",\n    \"geometry.obj\": \"{}\",\n    \"contacts.json\": \"{}\",\n    \"blueprint.json\": \"{}\",\n    \"blueprint.eth1\": \"{}\"\n  }},\n  \"atlas_manifest\": {}\n}}\n",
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
        sha256_hex(&atlas_bytes),
        sha256_hex(&glow_off_bytes),
        sha256_hex(obj_str.as_bytes()),
        sha256_hex(contacts.as_bytes()),
        sha256_hex(bp_json.as_bytes()),
        sha256_hex(&bp_eth1),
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

fn read_capped(path: &Path) -> Result<Vec<u8>, EtheliaError> {
    let meta = fs::metadata(path).map_err(|e| {
        EtheliaError::InvalidPackage(format!("missing file {}: {e}", path.display()))
    })?;
    if meta.len() as usize > MAX_PACKAGE_FILE_BYTES {
        return Err(EtheliaError::ResourceLimitExceeded {
            resource: "package_file_bytes",
            actual: meta.len() as usize,
            limit: MAX_PACKAGE_FILE_BYTES,
        });
    }
    Ok(fs::read(path)?)
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\": \"");
    let start = json.find(&needle)? + needle.len();
    let rest = &json[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn extract_json_u64_pair(json: &str, key: &str) -> Option<[usize; 2]> {
    let needle = format!("\"{key}\": [");
    let start = json.find(&needle)? + needle.len();
    let rest = &json[start..];
    let end = rest.find(']')?;
    let mut parts = rest[..end].split(',').map(|s| s.trim().parse::<usize>().ok());
    Some([parts.next()??, parts.next()??])
}

/// Independently validate an exported `ethelia.creature_package.v1` bundle:
/// - Resource caps on every file
/// - Per-file SHA-256 verification against `files_sha256`
/// - Full pure-Rust PNG decode & pixel/alpha/dimension validation
/// - Wavefront `.obj` finiteness & valid 1-based face indices
/// - Lossless `blueprint.eth1` decode & species-code cross-check
/// - Required structural markers inside `contacts.json`
pub fn validate_portable_package(dir: &Path) -> Result<PackageValidationReport, EtheliaError> {
    let manifest_bytes = read_capped(&dir.join("package_manifest.json"))?;
    let manifest = String::from_utf8(manifest_bytes).map_err(|_| {
        EtheliaError::InvalidPackage("package_manifest.json is not valid UTF-8".into())
    })?;
    if !manifest.contains("\"schema\": \"ethelia.creature_package.v1\"") {
        return Err(EtheliaError::InvalidPackage("unexpected package schema".into()));
    }
    let species_code = extract_json_string(&manifest, "species_code")
        .ok_or_else(|| EtheliaError::InvalidPackage("missing species_code".into()))?;
    let expected_atlas = extract_json_u64_pair(&manifest, "atlas_size")
        .ok_or_else(|| EtheliaError::InvalidPackage("missing atlas_size".into()))?;
    let manifest_sha = extract_json_string(&manifest, "manifest_sha256")
        .ok_or_else(|| EtheliaError::InvalidPackage("missing manifest_sha256".into()))?;

    let expected_files = [
        "atlas.png",
        "glow_off_preview.png",
        "geometry.obj",
        "contacts.json",
        "blueprint.json",
        "blueprint.eth1",
    ];
    let mut loaded: Vec<(&str, Vec<u8>)> = Vec::with_capacity(expected_files.len());
    for fname in expected_files {
        let bytes = read_capped(&dir.join(fname))?;
        let actual_sha = sha256_hex(&bytes);
        let expected_sha = extract_json_string(&manifest, fname).ok_or_else(|| {
            EtheliaError::InvalidPackage(format!("missing files_sha256 entry for {fname}"))
        })?;
        if actual_sha != expected_sha {
            return Err(EtheliaError::InvalidPackage(format!(
                "SHA-256 mismatch for {fname}: expected {expected_sha}, got {actual_sha}"
            )));
        }
        loaded.push((fname, bytes));
    }

    // 1. Independently decode and verify atlas.png and glow_off_preview.png
    let atlas = decode_rgba_png(&loaded[0].1)?;
    if [atlas.width, atlas.height] != expected_atlas {
        return Err(EtheliaError::InvalidPackage(format!(
            "atlas dimensions {:?} do not match manifest {:?}",
            [atlas.width, atlas.height],
            expected_atlas
        )));
    }
    let opaque_atlas_pixels = atlas.data.chunks_exact(4).filter(|p| p[3] > 0).count();
    if opaque_atlas_pixels == 0 {
        return Err(EtheliaError::InvalidPackage("atlas.png contains zero visible pixels".into()));
    }
    let glow_off = decode_rgba_png(&loaded[1].1)?;
    let opaque_glow = glow_off.data.chunks_exact(4).filter(|p| p[3] > 0).count();
    if opaque_glow == 0 {
        return Err(EtheliaError::InvalidPackage(
            "glow_off_preview.png contains zero visible pixels".into(),
        ));
    }

    // 2. Validate Wavefront .obj vertices & 1-based face indices
    let obj_text = std::str::from_utf8(&loaded[2].1)
        .map_err(|_| EtheliaError::InvalidPackage("geometry.obj is not valid UTF-8".into()))?;
    let mut mesh_vertices = 0usize;
    let mut mesh_faces = 0usize;
    for line in obj_text.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("v ") {
            let coords: Vec<&str> = rest.split_whitespace().collect();
            if coords.len() < 3 {
                return Err(EtheliaError::InvalidPackage("malformed OBJ vertex line".into()));
            }
            for c in &coords[..3] {
                let v = c.parse::<f32>().map_err(|_| {
                    EtheliaError::InvalidPackage("non-numeric OBJ vertex coordinate".into())
                })?;
                if !v.is_finite() {
                    return Err(EtheliaError::InvalidPackage("non-finite OBJ vertex coordinate".into()));
                }
            }
            mesh_vertices += 1;
        } else if let Some(rest) = trimmed.strip_prefix("f ") {
            let toks: Vec<&str> = rest.split_whitespace().collect();
            if toks.len() < 3 {
                return Err(EtheliaError::InvalidPackage("malformed OBJ face line".into()));
            }
            for t in toks {
                let idx_str = t.split('/').next().unwrap_or(t);
                let idx = idx_str.parse::<usize>().map_err(|_| {
                    EtheliaError::InvalidPackage("invalid OBJ face index".into())
                })?;
                if idx == 0 || idx > mesh_vertices {
                    return Err(EtheliaError::InvalidPackage(format!(
                        "OBJ face index {idx} out of range 1..={mesh_vertices}"
                    )));
                }
            }
            mesh_faces += 1;
        }
    }
    if mesh_vertices == 0 || mesh_faces == 0 {
        return Err(EtheliaError::InvalidPackage("geometry.obj is empty".into()));
    }

    // 3. Validate contacts.json required fields
    let contacts_text = std::str::from_utf8(&loaded[3].1)
        .map_err(|_| EtheliaError::InvalidPackage("contacts.json is not valid UTF-8".into()))?;
    for required in ["\"clip\"", "\"samples\"", "\"root_px\"", "\"contacts\""] {
        if !contacts_text.contains(required) {
            return Err(EtheliaError::InvalidPackage(format!(
                "contacts.json missing required field {required}"
            )));
        }
    }

    // 4. Validate blueprint.json and lossless blueprint.eth1 cross-match
    let bp_json = std::str::from_utf8(&loaded[4].1)
        .map_err(|_| EtheliaError::InvalidPackage("blueprint.json is not valid UTF-8".into()))?;
    if !bp_json.contains(&species_code) {
        return Err(EtheliaError::InvalidPackage(
            "blueprint.json species_code mismatch".into(),
        ));
    }
    let bp = CreatureBlueprint::from_compact_bytes(&loaded[5].1)?;
    if bp.names.species_code != species_code {
        return Err(EtheliaError::InvalidPackage(
            "blueprint.eth1 species_code mismatch".into(),
        ));
    }

    Ok(PackageValidationReport {
        species_code,
        atlas_size: [atlas.width, atlas.height],
        glow_off_size: [glow_off.width, glow_off.height],
        opaque_atlas_pixels,
        mesh_vertices,
        mesh_faces,
        verified_files: expected_files.len(),
        manifest_sha256: manifest_sha,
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
