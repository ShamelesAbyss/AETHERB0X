//! Demonstration B — The Mycelith Family
//! Expands Prometheus's Mycelith into a rich 12-member fungal clade:
//! - Family portrait gallery (all 12 variants across cap styles, hues, stages & leg counts)
//! - 7-stage ontogeny progression (Dormant -> Ancient Extraordinary)
//! - 8-frame contact-pinned 6-legged Hexa-Mycelith tripod gait strip + Atelier contacts.json
//! - Luminous social garden diorama
//! - Multi-voice 48 kHz fungal family choir WAV (written to `target/ethelia-demos/` or out_dir)

use eidolith::resonance_acoustics::write_pcm16_wav;
use eidolith_ethelia::anatomy::build_organism_sdf;
use eidolith_ethelia::bio_sonora::synthesize_clade_choir;
use eidolith_ethelia::blueprint::{
    CreatureBlueprint, DevelopmentalStage, DiscoveryTuning, ExpressedOrganism, RegionalEnvironment,
};
use eidolith_ethelia::chroma_bio::{bake_creature_ortho, generate_bio_palette};
use eidolith_ethelia::locomotion::{
    evaluate_creature_pose, export_creature_contacts_json, validate_creature_locomotion,
    CreatureClip,
};
use eidolith_ethelia::png_fast::write_png_compressed;
use eidolith_ethelia::taxonomy::{BodyPlan, EtheliaSeedKey, KingdomId};
use eidolith_prometheus::iconograph::BakeConfig;
use eidolith_prometheus::math::{lerp, SeedRng};
use eidolith_prometheus::png::ImageRgba;
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(env::args().nth(1).unwrap_or_else(|| "docs/ethelia".into()));
    let assets_dir = out_dir.join("assets");
    let evidence_dir = out_dir.join("evidence");
    let audio_dir = PathBuf::from(env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| "target".into())).join("ethelia-demos");
    fs::create_dir_all(&assets_dir).expect("assets dir");
    fs::create_dir_all(&evidence_dir).expect("evidence dir");
    fs::create_dir_all(&audio_dir).expect("audio dir");

    let members: [(&str, BodyPlan, DevelopmentalStage, f32, f32, u8); 12] = [
        ("SPORE POD", BodyPlan::MyceloidBiped, DevelopmentalStage::Dormant, 250.0, 175.0, 3),
        ("BUTTON PUFFLING", BodyPlan::MyceloidBiped, DevelopmentalStage::Hatchling, 326.0, 62.0, 3),
        ("MOSS HOPPER", BodyPlan::MyceloidBiped, DevelopmentalStage::Juvenile, 134.0, 92.0, 0),
        ("SANCTUARY CLASSIC", BodyPlan::MyceloidBiped, DevelopmentalStage::MatureAdult, 276.0, 174.0, 0),
        ("HEXA-MYCELITH", BodyPlan::HexapodArthropod, DevelopmentalStage::MatureAdult, 286.0, 168.0, 1),
        ("LANTERN POLLINATOR", BodyPlan::AvianWinged, DevelopmentalStage::YoungAdult, 212.0, 52.0, 2),
        ("CHANTERELLE SAGE", BodyPlan::MyceloidBiped, DevelopmentalStage::MatureAdult, 34.0, 58.0, 2),
        ("CORAL GUARDIAN", BodyPlan::ArmoredCarapace, DevelopmentalStage::Elder, 344.0, 186.0, 4),
        ("ABYSSAL VEIL", BodyPlan::AerostatMedusa, DevelopmentalStage::YoungAdult, 232.0, 178.0, 5),
        ("SLEEPING TRIO", BodyPlan::GelatinousAmoeboid, DevelopmentalStage::Juvenile, 294.0, 152.0, 3),
        ("ARCH-MYCELITH ELDER", BodyPlan::MyceloidBiped, DevelopmentalStage::Elder, 260.0, 132.0, 4),
        ("STAR-CROWN MYTHIC", BodyPlan::MyceloidBiped, DevelopmentalStage::AncientExtraordinary, 288.0, 48.0, 5),
    ];

    let mut clade = Vec::new();
    let mut clade_sprites = Vec::new();
    let size = 56usize;

    for (i, &(label, plan, stage, h1, h2, cap_style)) in members.iter().enumerate() {
        let key = EtheliaSeedKey::for_species(2026_7777, 1, 2, i as u32);
        let bp = CreatureBlueprint::generate(key, KingdomId::BioluminescentFungal, plan, stage, RegionalEnvironment::default(), DiscoveryTuning::default(), None);
        let mut org = ExpressedOrganism::from_blueprint(bp);
        org.hue_primary_deg = h1;
        org.hue_accent_deg = h2;
        org.cranial_ornament_kind = cap_style;
        org.bioluminescence = 0.85;
        if i == 1 {
            org.eye_scale = 1.65;
            org.head_scale = 1.45;
        }
        let pal = generate_bio_palette(KingdomId::BioluminescentFungal, h1, h2, None);
        let clip = if i == 9 { CreatureClip::Rest } else { CreatureClip::Curious };
        let pose = evaluate_creature_pose(&org, clip, 1);
        let sdf = build_organism_sdf(&org, &pal, &pose.hints, -0.35, pose.root_world_x);
        let (eye, target, span) = sdf.auto_camera(0.24);
        let cfg = BakeConfig {
            width: size,
            height: size,
            supersample: 2,
            eye,
            target,
            world_width: span,
            world_height: span,
            glow_enabled: true,
            ..BakeConfig::default()
        };
        let sprite = bake_creature_ortho(&sdf, &cfg, &pal).sprite;
        clade.push((label, org));
        clade_sprites.push(sprite);
    }

    // 1. 12-Member Clade Gallery (4x3)
    let cw = 136usize;
    let ch = 152usize;
    let mut gallery = ImageRgba::new(cw * 4 + 24, ch * 3 + 64, [12, 11, 22, 255]);
    gallery.draw_text(18, 14, "DEMO B: THE MYCELITH FUNGAL CLADE (12 MEMBERS)", 1, [132, 246, 228, 255]);
    gallery.draw_text(18, 30, "SHARED LINEAGE ACROSS CAP STYLES, LIFE STAGES, LEGS + ROLES", 1, [224, 214, 184, 255]);
    for (i, ((label, org), spr)) in clade.iter().zip(&clade_sprites).enumerate() {
        let col = i % 4;
        let row = i / 4;
        let px = 12 + col * cw;
        let py = 54 + row * ch;
        gallery.fill_rect(px + 2, py + 2, cw - 6, ch - 6, [20, 18, 34, 255]);
        gallery.stroke_rect(px + 2, py + 2, cw - 6, ch - 6, [74, 58, 112, 255]);
        gallery.blit_scaled((px + 11) as i32, (py + 8) as i32, spr, 2);
        gallery.draw_text(px + 8, py + 124, &label[..label.len().min(20)], 1, [244, 228, 178, 255]);
        let sub = format!("{} | {}", org.blueprint.stage.short_label(), org.blueprint.plan.short_label());
        gallery.draw_text(px + 8, py + 135, &sub[..sub.len().min(20)], 1, [142, 216, 212, 255]);
    }
    write_png_compressed(&gallery, &assets_dir.join("demo_b_mycelith_family_gallery.png")).expect("write clade gallery");

    // 2. 7-stage ontogeny + 8-frame contact-pinned 6-legged Hexa-Mycelith tripod gait
    let mut onto = ImageRgba::new(860, 310, [12, 11, 22, 255]);
    onto.draw_text(16, 14, "MYCELITH ONTOGENY (7 LIFE STAGES) + HEXA-MYCELITH 6-LEG TRIPOD GAIT", 1, [244, 222, 146, 255]);
    for (i, &st) in DevelopmentalStage::ALL.iter().enumerate() {
        let key = EtheliaSeedKey::for_species(2026_7777, 1, 2, 3);
        let mut org = ExpressedOrganism::from_blueprint(CreatureBlueprint::generate(key, KingdomId::BioluminescentFungal, BodyPlan::MyceloidBiped, st, RegionalEnvironment::default(), DiscoveryTuning::default(), None));
        org.cranial_ornament_kind = 0;
        org.hue_primary_deg = 276.0;
        org.hue_accent_deg = 174.0;
        let pal = generate_bio_palette(KingdomId::BioluminescentFungal, 276.0, 174.0, None);
        let pose = evaluate_creature_pose(&org, CreatureClip::Idle, 0);
        let sdf = build_organism_sdf(&org, &pal, &pose.hints, -0.35, pose.root_world_x);
        let (eye, target, span) = sdf.auto_camera(0.24);
        let spr = bake_creature_ortho(&sdf, &BakeConfig { width: 48, height: 48, supersample: 1, eye, target, world_width: span, world_height: span, ..BakeConfig::default() }, &pal).sprite;
        let px = 14 + i * 119;
        onto.fill_rect(px, 42, 112, 114, [20, 18, 34, 255]);
        onto.stroke_rect(px, 42, 112, 114, [72, 62, 108, 255]);
        onto.blit_scaled((px + 8) as i32, 46, &spr, 2);
        onto.draw_text(px + 8, 144, st.short_label(), 1, [218, 232, 244, 255]);
    }

    let hexa = &clade[4].1;
    let hexa_pal = generate_bio_palette(KingdomId::BioluminescentFungal, 286.0, 168.0, None);
    let loco_report = validate_creature_locomotion(hexa, CreatureClip::Walk, 48.0 / 1.9, 1.5);
    onto.draw_text(
        16,
        168,
        &format!("HEXA-MYCELITH 6-LEG TRIPOD WALK  |  MAX PIN DRIFT: {:.5} PX  |  GROUND PEN: {:.4} M  |  PASS: {}", loco_report.max_pin_drift_px, loco_report.max_ground_penetration_m, loco_report.pass),
        1,
        [118, 242, 224, 255],
    );
    for fi in 0..8 {
        let p = evaluate_creature_pose(hexa, CreatureClip::Walk, fi);
        let sdf = build_organism_sdf(hexa, &hexa_pal, &p.hints, -0.45, p.root_world_x);
        let (eye, target, span) = sdf.auto_camera(0.28);
        let spr = bake_creature_ortho(&sdf, &BakeConfig { width: 48, height: 48, supersample: 1, eye, target, world_width: span, world_height: span, ..BakeConfig::default() }, &hexa_pal).sprite;
        let px = 14 + fi * 104;
        onto.fill_rect(px, 186, 98, 112, [19, 18, 32, 255]);
        onto.stroke_rect(px, 186, 98, 112, [64, 78, 108, 255]);
        onto.blit_scaled((px + 1) as i32, 190, &spr, 2);
        onto.draw_line((px + 6) as i32, 272, (px + 92) as i32, 272, [242, 198, 88, 255]);
        onto.draw_text(px + 8, 286, &format!("F{fi:02} {}", if fi < 4 { "TRIPOD A" } else { "TRIPOD B" }), 1, [202, 226, 238, 255]);
    }
    write_png_compressed(&onto, &assets_dir.join("demo_b_mycelith_ontogeny_and_hexapod_walk.png")).expect("write ontogeny");

    // 3. Luminous Fungal Garden Social Scene
    let mut scene = ImageRgba::new(480, 260, [10, 12, 24, 255]);
    let mut rng = SeedRng::new(2026_8888);
    for y in 0..260 {
        let fy = y as f32 / 260.0;
        for x in 0..480 {
            let glow_c = 1.0 - (((x as f32 - 240.0).powi(2) + (y as f32 - 140.0).powi(2)).sqrt() / 220.0).clamp(0.0, 1.0);
            let r = lerp(10.0, 24.0, fy) + glow_c * 24.0;
            let g = lerp(12.0, 38.0, fy) + glow_c * 46.0;
            let b = lerp(24.0, 62.0, fy) + glow_c * 64.0;
            scene.set(x, y, [r as u8, g as u8, b as u8, 255]);
        }
    }
    // Mossy floor contour
    for x in 0..480 {
        let top = (182.0 + (x as f32 * 0.025).sin() * 8.0) as usize;
        for y in top..260 {
            let d = y - top;
            let col = if d < 6 { [44, 114, 78, 255] } else { [28, 34, 48, 255] };
            scene.set(x, y, col);
        }
    }
    // Place clade members socially around a glowing central lantern bloom
    scene.fill_circle(240, 166, 26, [92, 246, 232, 62]);
    scene.fill_circle(240, 166, 10, [224, 255, 248, 210]);
    let placements = [(11, 204, 102, 2), (10, 38, 114, 2), (3, 128, 132, 1), (1, 184, 142, 1), (4, 304, 138, 1), (2, 366, 140, 1), (6, 408, 122, 1), (9, 86, 146, 1)];
    for &(idx, px, py, sc) in &placements {
        let spr = &clade_sprites[idx];
        scene.fill_rect(px + 6 * sc, py + 47 * sc, 36 * sc, 4, [8, 10, 18, 125]);
        scene.blit_scaled(px as i32, py as i32, spr, sc);
    }
    for _ in 0..42 {
        let sx = rng.range(12.0, 468.0) as i32;
        let sy = rng.range(24.0, 210.0) as i32;
        scene.fill_circle(sx, sy, 2, [118, 248, 234, 65]);
        scene.set(sx as usize, sy as usize, [238, 255, 250, 255]);
    }
    scene.draw_text(14, 12, "LUMINOUS MYCELITH GARDEN: SOCIAL FAMILY GATHERING", 1, [146, 248, 232, 255]);
    write_png_compressed(&scene, &assets_dir.join("demo_b_mycelith_luminous_garden.png")).expect("write garden");

    let contacts = export_creature_contacts_json(hexa, CreatureClip::Walk, 48.0 / 1.9);
    fs::write(evidence_dir.join("demo_b_hexa_mycelith_contacts.json"), contacts).expect("write contacts");

    let orgs: Vec<ExpressedOrganism> = clade.iter().map(|c| c.1.clone()).collect();
    let wav = synthesize_clade_choir(&orgs, 4000, 2026_7777);
    write_pcm16_wav(&audio_dir.join("demo_b_mycelith_choir.wav"), &wav, eidolith_ethelia::bio_sonora::SAMPLE_RATE).expect("write wav");

    let report = format!(
        "{{\n  \"schema\": \"ethelia.mycelith_clade.v1\",\n  \"generator\": \"{}\",\n  \"member_count\": {},\n  \"hexa_mycelith_pin_drift_px\": {:.6},\n  \"hexa_mycelith_ground_pen_m\": {:.6},\n  \"hexa_mycelith_loco_pass\": {},\n  \"choir_wav_samples\": {}\n}}\n",
        eidolith_ethelia::ETHELIA_VERSION,
        clade.len(),
        loco_report.max_pin_drift_px,
        loco_report.max_ground_penetration_m,
        loco_report.pass,
        wav.len() / 2
    );
    fs::write(evidence_dir.join("demo_b_mycelith_clade.json"), report).expect("write clade json");
    println!("DEMO_B_MYCELITH_FAMILY_PASS members={} hexa_drift_px={:.6} loco_pass={}", clade.len(), loco_report.max_pin_drift_px, loco_report.pass);
}
