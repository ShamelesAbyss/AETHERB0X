//! Demonstration G — The Discovery Observatory
//! Headless CLI specimen inspector + illuminated natural history Codex plate
//! + self-contained offline interactive HTML5/Canvas/WebAudio Observatory app
//! + sample portable creature package (`ethelia.creature_package.v1`).

use eidolith_ethelia::anatomy::build_organism_sdf;
use eidolith_ethelia::blueprint::{
    CreatureBlueprint, DevelopmentalStage, DiscoveryTuning, ExpressedOrganism, RegionalEnvironment,
};
use eidolith_ethelia::chroma_bio::{bake_creature_ortho, generate_bio_palette};
use eidolith_ethelia::foundry::{bake_portable_creature_package, BakeTier, SharedSpeciesTemplate};
use eidolith_ethelia::locomotion::{evaluate_creature_pose, CreatureClip};
use eidolith_ethelia::observatory::{
    build_interactive_observatory_html, draw_skeleton_overlay, render_specimen_card,
};
use eidolith_ethelia::png_fast::write_png_compressed;
use eidolith_ethelia::taxonomy::{BodyPlan, EtheliaSeedKey, KingdomId};
use eidolith_prometheus::iconograph::BakeConfig;
use eidolith_prometheus::png::ImageRgba;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut out_dir = PathBuf::from("docs/ethelia");
    let mut world_seed = 2026_1230_u64;
    let mut species_ord = 42u32;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--seed" if i + 1 < args.len() => {
                world_seed = args[i + 1].parse().unwrap_or(world_seed);
                i += 2;
            }
            "--species" if i + 1 < args.len() => {
                species_ord = args[i + 1].parse().unwrap_or(species_ord);
                i += 2;
            }
            s if !s.starts_with("--") => {
                out_dir = PathBuf::from(s);
                i += 1;
            }
            _ => i += 1,
        }
    }

    let assets_dir = out_dir.join("assets");
    let evidence_dir = out_dir.join("evidence");
    let obs_dir = out_dir.join("observatory");
    let pkg_dir = PathBuf::from(env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| "target".into()))
        .join("ethelia-demos/sample_package");
    fs::create_dir_all(&assets_dir).expect("assets");
    fs::create_dir_all(&evidence_dir).expect("evidence");
    fs::create_dir_all(&obs_dir).expect("obs");

    let key = EtheliaSeedKey::for_species(world_seed, 3, -2, species_ord);
    let org = ExpressedOrganism::from_blueprint(CreatureBlueprint::generate(
        key,
        KingdomId::BioluminescentFungal,
        BodyPlan::MyceloidBiped,
        DevelopmentalStage::MatureAdult,
        RegionalEnvironment::default(),
        DiscoveryTuning::default(),
        None,
    ));
    let pal = generate_bio_palette(org.blueprint.kingdom, org.hue_primary_deg, org.hue_accent_deg, None);
    let pose = evaluate_creature_pose(&org, CreatureClip::Curious, 2);
    let sdf = build_organism_sdf(&org, &pal, &pose.hints, -0.35, pose.root_world_x);
    let (eye, target, span) = sdf.auto_camera(0.24);
    let cfg = BakeConfig { width: 56, height: 56, supersample: 2, eye, target, world_width: span, world_height: span, ..BakeConfig::default() };

    let t_bake = Instant::now();
    let spr = bake_creature_ortho(&sdf, &cfg, &pal).sprite;
    let bake_ms = t_bake.elapsed().as_secs_f64() * 1000.0;
    let skel = draw_skeleton_overlay(&pose, eye, target, span, -0.35, 56, [14, 18, 28, 255]);

    // Benchmark shared species template runtime recoloring vs offline raymarching
    let tpl = SharedSpeciesTemplate::from_baked(org.blueprint.names.species_code.clone(), spr.clone(), org.hue_primary_deg);
    let t_var = Instant::now();
    let mut variants = Vec::new();
    for v in 0..8 {
        variants.push(tpl.instantiate_variant((org.hue_primary_deg + v as f32 * 42.0) % 360.0, v as f32 * 0.08));
    }
    let var_ms_each = t_var.elapsed().as_secs_f64() * 1000.0 / 8.0;

    // Illuminated Observatory Codex Plate
    let card = render_specimen_card(&org, &spr, &skel, &pal);
    let mut plate = ImageRgba::new(736, 360, [10, 12, 20, 255]);
    plate.draw_text(16, 14, "DEMO G: DISCOVERY OBSERVATORY (CODEX + SHARED-TEMPLATE INSTANCING)", 1, [244, 222, 146, 255]);
    plate.blit(16, 38, &card);

    // Side-by-side Xenomorphic comparison card
    let xeno = ExpressedOrganism::from_seed_kingdom_plan(world_seed, species_ord + 7, KingdomId::XenomorphicUnknown, BodyPlan::AstralXenomorph, DevelopmentalStage::AncientExtraordinary);
    let xpal = generate_bio_palette(xeno.blueprint.kingdom, xeno.hue_primary_deg, xeno.hue_accent_deg, None);
    let xpose = evaluate_creature_pose(&xeno, CreatureClip::MagicalPulse, 2);
    let xsdf = build_organism_sdf(&xeno, &xpal, &xpose.hints, -0.45, xpose.root_world_x);
    let (xe, xt, xs) = xsdf.auto_camera(0.24);
    let xspr = bake_creature_ortho(&xsdf, &BakeConfig { width: 56, height: 56, supersample: 2, eye: xe, target: xt, world_width: xs, world_height: xs, ..BakeConfig::default() }, &xpal).sprite;
    let xskel = draw_skeleton_overlay(&xpose, xe, xt, xs, -0.45, 56, [14, 18, 28, 255]);
    let xcard = render_specimen_card(&xeno, &xspr, &xskel, &xpal);
    plate.blit(380, 38, &xcard);

    // Bottom strip: 1 Full Offline Bake vs 8 Shared-Template OKLab Variants
    plate.draw_text(18, 266, &format!("SHARED-TEMPLATE INSTANCING: FULL RAYMARCH = {:.1} MS  |  OKLAB VARIANT = {:.3} MS ({:.0}X FASTER)", bake_ms, var_ms_each, bake_ms / var_ms_each.max(0.001)), 1, [118, 240, 224, 255]);
    for (vi, vspr) in variants.iter().enumerate() {
        let px = 16 + vi * 88;
        plate.fill_rect(px, 282, 82, 66, [18, 22, 34, 255]);
        plate.stroke_rect(px, 282, 82, 66, [58, 76, 108, 255]);
        plate.blit(px as i32 + 13, 287, vspr);
        plate.draw_text(px + 8, 336, &format!("VAR #{}", vi + 1), 1, [202, 222, 238, 255]);
    }
    write_png_compressed(&plate, &assets_dir.join("demo_g_observatory_codex_plate.png")).expect("write plate");

    // Portable creature package
    let pkg = bake_portable_creature_package(&org, &pkg_dir, BakeTier::MobileCompact).expect("bake package");
    fs::write(evidence_dir.join("demo_g_sample_package_manifest.json"), &pkg.manifest_json).expect("write manifest");

    // Self-contained HTML5 Discovery Observatory embedding curated catalog JSON
    let cat_json = format!(
        "[{{\"common_name\":\"{}\",\"bauplan\":\"{}\",\"kingdom\":\"{}\",\"world_seed\":{},\"species_ordinal\":{},\"hue_primary_deg\":{:.1},\"hue_accent_deg\":{:.1},\"bioluminescence\":{:.2}}},{{\"common_name\":\"{}\",\"bauplan\":\"{}\",\"kingdom\":\"{}\",\"world_seed\":{},\"species_ordinal\":{},\"hue_primary_deg\":{:.1},\"hue_accent_deg\":{:.1},\"bioluminescence\":{:.2}}}]",
        org.blueprint.names.common_name, org.blueprint.plan.name(), org.blueprint.kingdom.name(), world_seed, species_ord, org.hue_primary_deg, org.hue_accent_deg, org.bioluminescence,
        xeno.blueprint.names.common_name, xeno.blueprint.plan.name(), xeno.blueprint.kingdom.name(), world_seed, species_ord + 7, xeno.hue_primary_deg, xeno.hue_accent_deg, xeno.bioluminescence
    );
    let html = build_interactive_observatory_html(&cat_json);
    fs::write(obs_dir.join("ethelia_discovery_observatory.html"), &html).expect("write html");
    println!(
        "DEMO_G_OBSERVATORY_PASS package_frames={} mesh_tris={} full_bake_ms={:.1} variant_ms={:.3} html_bytes={}",
        pkg.frame_count, pkg.mesh_triangles, bake_ms, var_ms_each, html.len()
    );
}
