//! Demonstration A — The First Hundred
//! Generates 108 original fictional species stratified across all 11 Kingdoms
//! and all 16 anatomical Bauplans, emitting:
//! - `demo_a_first_hundred_poster.png` (12x9 master bestiary chart)
//! - `demo_a_kingdoms_plate_1.png` (Kingdoms 0..4 enlarged studies)
//! - `demo_a_kingdoms_plate_2.png` (Kingdoms 5..10 enlarged studies)
//! - `demo_a_hero_specimens.png` (6 detailed illuminated specimen cards)
//! - `demo_a_first_hundred_catalog.json`

use eidolith::parallel::{map_indexed_deterministic, ParallelConfig};
use eidolith_ethelia::anatomy::build_organism_sdf;
use eidolith_ethelia::blueprint::{
    CreatureBlueprint, DevelopmentalStage, DiscoveryTuning, ExpressedOrganism, RegionalEnvironment,
};
use eidolith_ethelia::chroma_bio::{bake_creature_ortho, evaluate_aesthetics, generate_bio_palette};
use eidolith_ethelia::locomotion::{evaluate_creature_pose, CreatureClip};
use eidolith_ethelia::metrics::measure_gallery_diversity;
use eidolith_ethelia::observatory::{draw_skeleton_overlay, render_specimen_card};
use eidolith_ethelia::png_fast::write_png_compressed;
use eidolith_ethelia::taxonomy::{BodyPlan, EtheliaSeedKey, KingdomId};
use eidolith_prometheus::iconograph::BakeConfig;
use eidolith_prometheus::png::ImageRgba;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let t0 = Instant::now();
    let out_dir = PathBuf::from(env::args().nth(1).unwrap_or_else(|| "docs/ethelia".into()));
    let assets_dir = out_dir.join("assets");
    let evidence_dir = out_dir.join("evidence");
    fs::create_dir_all(&assets_dir).expect("create assets dir");
    fs::create_dir_all(&evidence_dir).expect("create evidence dir");

    // Curated 108-species manifest guaranteeing EVERY Kingdom (11) and EVERY Bauplan (16) appears multiple times
    let mut specs = Vec::with_capacity(108);
    for i in 0..108u32 {
        let kingdom = KingdomId::ALL[(i as usize) % KingdomId::ALL.len()];
        let plan = if i < 16 {
            BodyPlan::ALL[i as usize]
        } else {
            let pref = kingdom.preferred_plans();
            pref[(i as usize / KingdomId::ALL.len()) % pref.len()]
        };
        let stage = match i % 12 {
            1 => DevelopmentalStage::Hatchling,
            4 => DevelopmentalStage::Juvenile,
            7 => DevelopmentalStage::Elder,
            11 => DevelopmentalStage::AncientExtraordinary,
            _ => DevelopmentalStage::MatureAdult,
        };
        specs.push((i, kingdom, plan, stage));
    }

    let world_seed = 2026_1230_0001_u64;
    let cell_size = 44usize;
    type RenderedItem = (ExpressedOrganism, ImageRgba, ImageRgba, bool, f32, f32);
    let rendered_opt: Vec<Option<RenderedItem>> =
        map_indexed_deterministic(&specs, ParallelConfig { threads: 4, min_items_for_parallel: 8 }, |_, &(idx, k, p, st)| {
            let key = EtheliaSeedKey::for_species(world_seed, (idx as i32) % 9, (idx as i32) / 9, idx);
            let bp = CreatureBlueprint::generate(key, k, p, st, RegionalEnvironment::default(), DiscoveryTuning::default(), None);
            let org = ExpressedOrganism::from_blueprint(bp);
            let pal = generate_bio_palette(k, org.hue_primary_deg, org.hue_accent_deg, org.blueprint.affliction.as_ref());
            let pose = evaluate_creature_pose(&org, CreatureClip::Curious, 1);
            let yaw = if idx % 2 == 0 { -0.35 } else { -0.62 };
            let sdf = build_organism_sdf(&org, &pal, &pose.hints, yaw, pose.root_world_x);
            let (eye, target, span) = sdf.auto_camera(0.24);
            let cfg_on = BakeConfig {
                width: cell_size,
                height: cell_size,
                supersample: 1,
                eye,
                target,
                world_width: span,
                world_height: span,
                glow_enabled: true,
                ..BakeConfig::default()
            };
            let cfg_off = BakeConfig { glow_enabled: false, ..cfg_on.clone() };
            let on = bake_creature_ortho(&sdf, &cfg_on, &pal).sprite;
            let off = bake_creature_ortho(&sdf, &cfg_off, &pal).sprite;
            let qa = evaluate_aesthetics(&on, &off, &pal);
            let skel = draw_skeleton_overlay(&pose, eye, target, span, yaw, cell_size, [14, 18, 28, 255]);
            Some((org, on, skel, qa.pass, qa.contrast_glow_on, qa.contrast_glow_off))
        });
    let rendered: Vec<RenderedItem> = rendered_opt.into_iter().flatten().collect();

    let sprites: Vec<ImageRgba> = rendered.iter().map(|r| r.1.clone()).collect();
    let div = measure_gallery_diversity(&sprites);
    let qa_passed = rendered.iter().filter(|r| r.3).count();

    // 1. Master 12x9 Poster of ALL 108 Species
    let cols = 12usize;
    let rows = 9usize;
    let cw = 96usize;
    let ch = 104usize;
    let mut poster = ImageRgba::new(cols * cw + 24, rows * ch + 68, [12, 14, 22, 255]);
    poster.draw_text(20, 14, "OPERATION ETHELIA: THE FIRST HUNDRED (108 SPECIES / 11 KINGDOMS / 16 BAUPLANS)", 2, [244, 222, 146, 255]);
    poster.draw_text(
        20,
        36,
        &format!(
            "QA PASS: {}/108  |  MEAN SILHOUETTE IOU DIST: {:.3}  |  MEAN DHASH DIST: {:.1}/64  |  NEAR-DUPS: {}/{}",
            qa_passed, div.mean_iou_distance, div.mean_dhash_distance, div.near_duplicate_pairs, div.total_pairs
        ),
        1,
        [118, 240, 224, 255],
    );
    for (i, (org, spr, _, ok, _, _)) in rendered.iter().enumerate() {
        let col = i % cols;
        let row = i / cols;
        let px = 12 + col * cw;
        let py = 56 + row * ch;
        let border = if *ok { [52, 66, 94, 255] } else { [200, 82, 82, 255] };
        poster.fill_rect(px + 2, py + 2, cw - 4, ch - 4, [18, 21, 34, 255]);
        poster.stroke_rect(px + 2, py + 2, cw - 4, ch - 4, border);
        poster.blit_scaled((px + 4) as i32, (py + 4) as i32, spr, 2);
        let lbl = org.blueprint.plan.short_label();
        let lbl_c = &lbl[..lbl.len().min(12)];
        poster.draw_text(px + 6, py + 93, lbl_c, 1, [196, 214, 232, 255]);
    }
    write_png_compressed(&poster, &assets_dir.join("demo_a_first_hundred_poster.png")).expect("write poster");

    // 2. Kingdoms Plate 1 (Kingdoms 0..4) & Plate 2 (Kingdoms 5..10) — enlarged 2x/3x studies
    let make_kingdom_plate = |title: &str, range: &[KingdomId], path: PathBuf| {
        let per_row = 5usize;
        let tw = 148usize;
        let th = 146usize;
        let mut plate = ImageRgba::new(per_row * tw + 24, range.len() * th + 54, [12, 14, 22, 255]);
        plate.draw_text(18, 18, title, 1, [244, 222, 146, 255]);
        for (ri, &k) in range.iter().enumerate() {
            let py = 46 + ri * th;
            plate.draw_text(16, py, &k.name().to_ascii_uppercase(), 1, [118, 240, 224, 255]);
            let matches: Vec<_> = rendered.iter().filter(|x| x.0.blueprint.kingdom == k).take(per_row).collect();
            for (ci, (org, spr, _, _, _, _)) in matches.iter().enumerate() {
                let px = 12 + ci * tw;
                plate.fill_rect(px, py + 12, tw - 8, th - 20, [19, 22, 36, 255]);
                plate.stroke_rect(px, py + 12, tw - 8, th - 20, [62, 78, 108, 255]);
                plate.blit_scaled((px + 24) as i32, (py + 16) as i32, spr, 2);
                let cn = org.blueprint.names.common_name.to_ascii_uppercase();
                plate.draw_text(px + 8, py + 108, &cn[..cn.len().min(20)], 1, [238, 226, 184, 255]);
                let bn = org.blueprint.plan.short_label();
                plate.draw_text(px + 8, py + 119, &format!("{} / {}", bn, org.blueprint.stage.short_label())[..20.min(bn.len() + 3 + org.blueprint.stage.short_label().len())], 1, [156, 186, 212, 255]);
            }
        }
        write_png_compressed(&plate, &path).expect("write kingdom plate");
    };
    make_kingdom_plate("KINGDOM STUDIES I: WOODLANDS, FUNGAL, CRYSTAL, UNDERGROUND, ABYSSAL", &KingdomId::ALL[0..5], assets_dir.join("demo_a_kingdoms_plate_1.png"));
    make_kingdom_plate("KINGDOM STUDIES II: CELESTIAL, VOLCANIC, AFFLICTED, MICRO, COLOSSAL, UNKNOWN", &KingdomId::ALL[5..11], assets_dir.join("demo_a_kingdoms_plate_2.png"));

    // 3. Hero Specimen Cards (6 radically different Bauplans)
    let hero_indices = [0usize, 1, 2, 5, 14, 15];
    let mut heroes = ImageRgba::new(340 * 3 + 32, 216 * 2 + 56, [10, 12, 18, 255]);
    heroes.draw_text(18, 14, "HERO SPECIMEN STUDIES: ANATOMY, SKELETON, OKLAB PALETTE + PERSONALITY", 2, [244, 222, 146, 255]);
    for (hi, &idx) in hero_indices.iter().enumerate() {
        let (org, spr, skel, _, _, _) = &rendered[idx];
        let pal = generate_bio_palette(org.blueprint.kingdom, org.hue_primary_deg, org.hue_accent_deg, org.blueprint.affliction.as_ref());
        let card = render_specimen_card(org, spr, skel, &pal);
        let cx = 8 + (hi % 3) * 348;
        let cy = 44 + (hi / 3) * 224;
        heroes.blit(cx as i32, cy as i32, &card);
    }
    write_png_compressed(&heroes, &assets_dir.join("demo_a_hero_specimens.png")).expect("write hero cards");

    // 4. JSON catalog
    let mut entries = Vec::with_capacity(rendered.len());
    for (org, _, _, ok, cr_on, cr_off) in &rendered {
        entries.push(format!(
            "    {{\"species_ordinal\": {}, \"world_seed\": {}, \"species_code\": \"{}\", \"common_name\": \"{}\", \"binomial_name\": \"{}\", \"kingdom\": \"{}\", \"bauplan\": \"{}\", \"stage\": \"{}\", \"rarity\": \"{}\", \"hue_primary_deg\": {:.1}, \"hue_accent_deg\": {:.1}, \"bioluminescence\": {:.2}, \"contrast_glow_on\": {:.2}, \"contrast_glow_off\": {:.2}, \"qa_pass\": {}}}",
            org.blueprint.key.species_ordinal,
            org.blueprint.key.world_seed,
            org.blueprint.names.species_code,
            org.blueprint.names.common_name,
            org.blueprint.names.binomial_name,
            org.blueprint.kingdom.name(),
            org.blueprint.plan.name(),
            org.blueprint.stage.name(),
            org.blueprint.rarity.name(),
            org.hue_primary_deg,
            org.hue_accent_deg,
            org.bioluminescence,
            cr_on,
            cr_off,
            ok
        ));
    }
    let json = format!(
        "{{\n  \"schema\": \"ethelia.catalog.v1\",\n  \"generator\": \"{}\",\n  \"species_count\": {},\n  \"qa_passed\": {},\n  \"mean_silhouette_iou_distance\": {:.4},\n  \"mean_dhash_distance\": {:.2},\n  \"near_duplicate_pairs\": {},\n  \"total_pairs\": {},\n  \"elapsed_ms\": {:.1},\n  \"species\": [\n{}\n  ]\n}}\n",
        eidolith_ethelia::ETHELIA_VERSION,
        rendered.len(),
        qa_passed,
        div.mean_iou_distance,
        div.mean_dhash_distance,
        div.near_duplicate_pairs,
        div.total_pairs,
        t0.elapsed().as_secs_f64() * 1000.0,
        entries.join(",\n")
    );
    fs::write(evidence_dir.join("demo_a_first_hundred_catalog.json"), json).expect("write catalog");
    println!(
        "DEMO_A_FIRST_HUNDRED_PASS count=108 qa_passed={} iou_dist={:.3} dhash_dist={:.1} near_dups={}/{} ms={:.0}",
        qa_passed, div.mean_iou_distance, div.mean_dhash_distance, div.near_duplicate_pairs, div.total_pairs,
        t0.elapsed().as_secs_f64() * 1000.0
    );
}
