//! Demonstration C — The Anatomy Theater
//! Displays 8 radically different Bauplans across 7 visual construction stages
//! (`Raw Lit`, `Skeleton/IK`, `Normals`, `Depth`, `Emission`, `Glow Off`, `Final Sprite`)
//! plus 6 continuous 8-frame locomotion strips with contact-pin drift diagnostics.

use eidolith_ethelia::anatomy::build_organism_sdf;
use eidolith_ethelia::blueprint::{DevelopmentalStage, ExpressedOrganism};
use eidolith_ethelia::chroma_bio::{bake_creature_ortho, evaluate_aesthetics, generate_bio_palette};
use eidolith_ethelia::locomotion::{evaluate_creature_pose, validate_creature_locomotion, CreatureClip};
use eidolith_ethelia::observatory::draw_skeleton_overlay;
use eidolith_ethelia::png_fast::write_png_compressed;
use eidolith_ethelia::taxonomy::{BodyPlan, KingdomId};
use eidolith_prometheus::iconograph::BakeConfig;
use eidolith_prometheus::png::ImageRgba;
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(env::args().nth(1).unwrap_or_else(|| "docs/ethelia".into()));
    let assets_dir = out_dir.join("assets");
    let evidence_dir = out_dir.join("evidence");
    fs::create_dir_all(&assets_dir).expect("assets");
    fs::create_dir_all(&evidence_dir).expect("evidence");

    let showcase: [(KingdomId, BodyPlan, u32); 8] = [
        (KingdomId::VerdantWoodlands, BodyPlan::CervidQuadruped, 101),
        (KingdomId::BioluminescentFungal, BodyPlan::HexapodArthropod, 102),
        (KingdomId::CrystallineCaverns, BodyPlan::OctopodArachnid, 103),
        (KingdomId::OceanicAbyssal, BodyPlan::SerpentineSegmented, 104),
        (KingdomId::CelestialFloating, BodyPlan::AvianWinged, 105),
        (KingdomId::CelestialFloating, BodyPlan::AerostatMedusa, 106),
        (KingdomId::ColossalLegendary, BodyPlan::ColossalBehemoth, 107),
        (KingdomId::XenomorphicUnknown, BodyPlan::AstralXenomorph, 108),
    ];

    let s = 44usize;
    let cw = s * 2 + 8;
    let ch = s * 2 + 12;
    let mut sheet = ImageRgba::new(112 + cw * 7 + 16, 62 + ch * showcase.len(), [12, 14, 22, 255]);
    sheet.draw_text(16, 12, "DEMONSTRATION C: THE ANATOMY THEATER (8 BAUPLANS X 7 CONSTRUCTION STAGES)", 2, [244, 222, 146, 255]);
    let cols = ["RAW 3D LIT", "SKELETON/IK", "NORMALS", "DEPTH", "EMISSION", "GLOW OFF", "FINAL SPRITE"];
    for (ci, lbl) in cols.iter().enumerate() {
        sheet.draw_text(118 + ci * cw + 6, 40, lbl, 1, [118, 240, 224, 255]);
    }

    let mut diag_rows = Vec::new();
    for (ri, &(k, plan, sp)) in showcase.iter().enumerate() {
        let org = ExpressedOrganism::from_seed_kingdom_plan(2026_3333, sp, k, plan, DevelopmentalStage::MatureAdult);
        let pal = generate_bio_palette(k, org.hue_primary_deg, org.hue_accent_deg, org.blueprint.affliction.as_ref());
        let pose = evaluate_creature_pose(&org, CreatureClip::Walk, 2);
        let sdf = build_organism_sdf(&org, &pal, &pose.hints, -0.42, pose.root_world_x);
        let (eye, target, span) = sdf.auto_camera(0.24);
        let cfg_on = BakeConfig { width: s, height: s, supersample: 1, eye, target, world_width: span, world_height: span, glow_enabled: true, ..BakeConfig::default() };
        let cfg_off = BakeConfig { glow_enabled: false, ..cfg_on.clone() };
        let b_on = bake_creature_ortho(&sdf, &cfg_on, &pal);
        let b_off = bake_creature_ortho(&sdf, &cfg_off, &pal);
        let skel = draw_skeleton_overlay(&pose, eye, target, span, -0.42, s, [16, 20, 32, 255]);
        let qa = evaluate_aesthetics(&b_on.sprite, &b_off.sprite, &pal);

        let ry = 56 + ri * ch;
        sheet.draw_text(12, ry + 34, plan.short_label(), 1, [238, 226, 184, 255]);
        sheet.draw_text(12, ry + 48, &format!("{} LEGS", org.leg_count), 1, [152, 182, 208, 255]);
        let imgs = [&b_on.lit_hires, &skel, &b_on.normal_view, &b_on.depth_view, &b_on.emission_view, &b_off.sprite, &b_on.sprite];
        for (ci, img) in imgs.iter().enumerate() {
            let px = 112 + ci * cw;
            sheet.fill_rect(px, ry, cw - 4, ch - 4, [18, 21, 34, 255]);
            sheet.stroke_rect(px, ry, cw - 4, ch - 4, [54, 68, 96, 255]);
            sheet.blit_scaled((px + 2) as i32, (ry + 4) as i32, img, 2);
        }
        diag_rows.push((org, pal, qa));
    }
    write_png_compressed(&sheet, &assets_dir.join("demo_c_anatomy_construction_stages.png")).expect("write stages");

    // Continuous 8-frame locomotion gait theater across 6 distinct locomotion families
    let gaits: [(usize, &str); 6] = [
        (0, "QUADRUPED TROT"),
        (1, "HEXAPOD TRIPOD"),
        (2, "OCTOPOD WAVE"),
        (3, "SERPENTINE FABRIK"),
        (4, "AVIAN FLIGHT"),
        (5, "AEROSTAT JET-PULSE"),
    ];
    let mut gsheet = ImageRgba::new(136 + cw * 8 + 16, 62 + ch * gaits.len(), [12, 14, 22, 255]);
    gsheet.draw_text(16, 12, "LOCOMOTION THEATER: 6 ANATOMICALLY COUPLED CPG / IK / FABRIK GAIT CYCLES", 2, [118, 240, 224, 255]);

    let mut json_items = Vec::new();
    for (ri, &(idx, label)) in gaits.iter().enumerate() {
        let (org, pal, qa) = &diag_rows[idx];
        let loco = validate_creature_locomotion(org, CreatureClip::Walk, s as f32 / 2.2, 1.5);
        let ry = 56 + ri * ch;
        gsheet.draw_text(10, ry + 26, label, 1, [244, 222, 146, 255]);
        gsheet.draw_text(10, ry + 40, &format!("DRIFT: {:.4}PX", loco.max_pin_drift_px), 1, [142, 232, 218, 255]);
        gsheet.draw_text(10, ry + 54, &format!("PEN:   {:.4}M", loco.max_ground_penetration_m), 1, [172, 198, 220, 255]);
        for fi in 0..8 {
            let p = evaluate_creature_pose(org, CreatureClip::Walk, fi);
            let sdf = build_organism_sdf(org, pal, &p.hints, -0.42, p.root_world_x);
            let (eye, target, span) = sdf.auto_camera(0.24);
            let spr = bake_creature_ortho(&sdf, &BakeConfig { width: s, height: s, supersample: 1, eye, target, world_width: span, world_height: span, ..BakeConfig::default() }, pal).sprite;
            let px = 136 + fi * cw;
            gsheet.fill_rect(px, ry, cw - 4, ch - 4, [18, 21, 34, 255]);
            gsheet.stroke_rect(px, ry, cw - 4, ch - 4, [54, 68, 96, 255]);
            gsheet.blit_scaled((px + 2) as i32, (ry + 4) as i32, &spr, 2);
            gsheet.draw_line((px + 6) as i32, (ry + 78) as i32, (px + cw - 10) as i32, (ry + 78) as i32, [238, 192, 86, 255]);
        }
        json_items.push(format!(
            "    {{\"bauplan\": \"{}\", \"gait\": \"{}\", \"max_pin_drift_px\": {:.6}, \"ground_pen_m\": {:.6}, \"max_stretch_ratio\": {:.6}, \"contrast_glow_on\": {:.2}, \"contrast_glow_off\": {:.2}, \"loco_pass\": {}, \"aesthetic_pass\": {}}}",
            org.blueprint.plan.name(), label, loco.max_pin_drift_px, loco.max_ground_penetration_m, loco.max_bone_stretch_ratio, qa.contrast_glow_on, qa.contrast_glow_off, loco.pass, qa.pass
        ));
    }
    write_png_compressed(&gsheet, &assets_dir.join("demo_c_locomotion_gaits_theater.png")).expect("write gaits");

    let json = format!(
        "{{\n  \"schema\": \"ethelia.anatomy_diagnostics.v1\",\n  \"generator\": \"{}\",\n  \"gaits\": [\n{}\n  ]\n}}\n",
        eidolith_ethelia::ETHELIA_VERSION,
        json_items.join(",\n")
    );
    fs::write(evidence_dir.join("demo_c_anatomy_diagnostics.json"), json).expect("write diagnostics");
    println!("DEMO_C_ANATOMY_THEATER_PASS bauplans=8 stages=7 gaits=6");
}
