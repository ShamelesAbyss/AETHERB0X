//! Demonstration D — The Living Terrarium
//! Runs a 1,200-tick multi-habitat ecosystem with 6 interacting species (using
//! real `eidolith::cortex` recurrent controllers and `eidolith::mnemosyne` bounded
//! social memory) plus a returning Visitor triggering the Shy -> Curious ->
//! Companion trust arc.

use eidolith::aegis_governor::AegisProfile;
use eidolith_ethelia::anatomy::build_organism_sdf;
use eidolith_ethelia::behavior::{CognitiveCompanionSim, PersonalityVector};
use eidolith_ethelia::blueprint::{DevelopmentalStage, ExpressedOrganism};
use eidolith_ethelia::chroma_bio::{bake_creature_ortho, generate_bio_palette};
use eidolith_ethelia::ecosystem_sim::{EtheliaEcosystemWorld, SimLodLevel};
use eidolith_ethelia::locomotion::{evaluate_creature_pose, CreatureClip};
use eidolith_ethelia::png_fast::write_png_compressed;
use eidolith_ethelia::taxonomy::{BodyPlan, KingdomId};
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
    fs::create_dir_all(&assets_dir).expect("assets");
    fs::create_dir_all(&evidence_dir).expect("evidence");

    // Pre-bake 6 ecological inhabitants
    let cast: [(KingdomId, BodyPlan, u32); 6] = [
        (KingdomId::VerdantWoodlands, BodyPlan::HexapodArthropod, 1),   // Pollinator
        (KingdomId::VerdantWoodlands, BodyPlan::CervidQuadruped, 2),    // Herbivore
        (KingdomId::BioluminescentFungal, BodyPlan::MyceloidBiped, 3),  // MycoCultivator
        (KingdomId::CrystallineCaverns, BodyPlan::ArmoredCarapace, 4),  // Lithovore
        (KingdomId::BioluminescentFungal, BodyPlan::GelatinousAmoeboid, 5), // Scavenger
        (KingdomId::OceanicAbyssal, BodyPlan::SerpentineSegmented, 6),  // Predator
    ];
    let mut sprites = Vec::new();
    for &(k, p, sp) in &cast {
        let org = ExpressedOrganism::from_seed_kingdom_plan(2026_4444, sp, k, p, DevelopmentalStage::MatureAdult);
        let pal = generate_bio_palette(k, org.hue_primary_deg, org.hue_accent_deg, None);
        let pose = evaluate_creature_pose(&org, CreatureClip::Idle, 0);
        let sdf = build_organism_sdf(&org, &pal, &pose.hints, -0.35, pose.root_world_x);
        let (eye, target, span) = sdf.auto_camera(0.24);
        let spr = bake_creature_ortho(&sdf, &BakeConfig { width: 32, height: 32, supersample: 1, eye, target, world_width: span, world_height: span, ..BakeConfig::default() }, &pal).sprite;
        sprites.push(spr);
    }

    // Run 1,200-tick Living Ecosystem + verify LOD fold/unfold conservation mid-run!
    let mut world = EtheliaEcosystemWorld::new(2026_4444, AegisProfile::Balanced);
    let mut epoch_snaps = Vec::new();
    for t in 1..=1200 {
        world.step_tick();
        if t == 400 {
            let before = world.total_tracked_individuals();
            world.fold_to_lod(SimLodLevel::Level0Dormant);
            assert_eq!(world.total_tracked_individuals(), before);
            world.unfold_to_lod(SimLodLevel::Level2ActiveIndividuals);
            assert_eq!(world.total_tracked_individuals(), before);
        }
        if matches!(t, 60 | 320 | 640 | 1120) {
            epoch_snaps.push((t, world.current_light_level(), world.active_entities.clone()));
        }
    }

    // Run CORTEX + MNEMOSYNE divergent visitor trust arc (3 distinct personalities!)
    let mut cog = CognitiveCompanionSim::new(2026_4444);
    let cur_p = PersonalityVector { curiosity: 0.92, confidence: 0.65, caution: 0.18, playfulness: 0.88, sociability: 0.84, independence: 0.25, aggression: 0.05, patience: 0.72, territoriality: 0.15, loyalty: 0.90, fear: 0.14, boldness: 0.80, intelligence: 0.82, adaptability: 0.80, exploration: 0.86, resource_focus: 0.55 };
    let bal_p = PersonalityVector { curiosity: 0.54, confidence: 0.45, caution: 0.55, playfulness: 0.45, sociability: 0.52, independence: 0.58, aggression: 0.12, patience: 0.60, territoriality: 0.35, loyalty: 0.58, fear: 0.45, boldness: 0.50, intelligence: 0.68, adaptability: 0.55, exploration: 0.50, resource_focus: 0.55 };
    let shy_p = PersonalityVector { curiosity: 0.28, confidence: 0.22, caution: 0.92, playfulness: 0.20, sociability: 0.22, independence: 0.88, aggression: 0.08, patience: 0.75, territoriality: 0.48, loyalty: 0.35, fear: 0.84, boldness: 0.20, intelligence: 0.76, adaptability: 0.40, exploration: 0.25, resource_focus: 0.60 };
    cog.add_individual(101, cur_p);
    cog.add_individual(102, bal_p);
    cog.add_individual(103, shy_p);

    let mut trust_hist: [Vec<f32>; 3] = [Vec::new(), Vec::new(), Vec::new()];
    let mut final_stages = Vec::new();
    for visit in 0..8u64 {
        let brought_gift = visit == 2 || visit == 5;
        let peaceful = visit != 4; // One accidental startling event at visit 4!
        let res = cog.record_visitor_encounter(visit * 40 + 10, 999, peaceful, brought_gift);
        for (i, &(_, trust, st, _)) in res.iter().enumerate() {
            trust_hist[i].push(trust);
            if visit == 7 {
                final_stages.push((i, trust, st));
            }
        }
    }

    // 1. 4-Epoch Terrarium Snapshot Strip
    let pw = 420usize;
    let ph = 200usize;
    let mut terr = ImageRgba::new(pw * 2 + 24, ph * 2 + 64, [12, 14, 22, 255]);
    terr.draw_text(16, 16, "DEMO D: THE LIVING TERRARIUM (1,200 TICKS / 3 BIOME ZONES / 6 SPECIES)", 1, [132, 246, 228, 255]);
    let epoch_labels = ["T=0060 DAWN: POLLINATION + GRAZING", "T=0320 MIDDAY: PEAK BIOMASS", "T=0640 DROUGHT PULSE: SHELTER + ADAPT", "T=1120 NIGHT: FUNGAL GARDEN RECOVERY"];
    for (ei, &(_tick, light, ref ents)) in epoch_snaps.iter().enumerate() {
        let ox = 12 + (ei % 2) * (pw + 8);
        let oy = 46 + (ei / 2) * (ph + 8);
        // 3 habitat zones: Meadow (left), Fungal Grove (center), Crystal Cave (right)
        for y in 0..ph {
            let fy = y as f32 / ph as f32;
            for x in 0..pw {
                let fx = x as f32 / pw as f32;
                let (br, bg, bb) = if fx < 0.42 {
                    (lerp(24.0, 42.0, light), lerp(44.0, 94.0, light), lerp(34.0, 56.0, light))
                } else if fx < 0.72 {
                    (lerp(26.0, 38.0, light), lerp(20.0, 36.0, light), lerp(52.0, 74.0, light))
                } else {
                    (lerp(18.0, 28.0, light), lerp(36.0, 56.0, light), lerp(58.0, 82.0, light))
                };
                let v = 0.72 + fy * 0.28;
                terr.set(ox + x, oy + y, [(br * v) as u8, (bg * v) as u8, (bb * v) as u8, 255]);
            }
        }
        // Subtle glow nodes for fungal & crystal zones
        terr.fill_circle((ox + 240) as i32, (oy + 112) as i32, 34, [96, 246, 232, 42]);
        terr.fill_circle((ox + 358) as i32, (oy + 104) as i32, 30, [118, 208, 255, 44]);
        let mut sr = SeedRng::new(ei as u64 + 7);
        for _ in 0..14 {
            let sx = ox + (sr.next_u64() as usize % (pw - 8)) + 4;
            let sy = oy + 28 + (sr.next_u64() as usize % (ph - 36));
            terr.set(sx, sy, [178, 252, 238, 170]);
        }
        for ent in ents.iter().take(32) {
            let ex = ox + (ent.x * (pw - 36) as f32) as usize;
            let ey = oy + (ent.y * (ph - 52) as f32) as usize + 18;
            terr.blit(ex as i32, ey as i32, &sprites[ent.species_idx % sprites.len()]);
        }
        terr.stroke_rect(ox, oy, pw, ph, [72, 92, 126, 255]);
        terr.fill_rect(ox + 2, oy + 2, pw - 4, 18, [12, 14, 22, 195]);
        terr.draw_text(ox + 8, oy + 7, epoch_labels[ei], 1, [244, 228, 178, 255]);
    }
    write_png_compressed(&terr, &assets_dir.join("demo_d_terrarium_epochs.png")).expect("write terrarium");

    // 2. Ecology Curves + Individual Visitor Trust Arc Chart
    let mut chart = ImageRgba::new(880, 320, [14, 16, 26, 255]);
    chart.draw_text(18, 16, "ECOSYSTEM FEEDBACK (HOLLING II + DROUGHT RECOVERY) + MNEMOSYNE VISITOR TRUST ARC", 1, [244, 222, 146, 255]);

    // Left plot: Populations & Resources
    let lx = 36usize;
    let ly = 48usize;
    let lw = 470usize;
    let lh = 220usize;
    chart.fill_rect(lx, ly, lw, lh, [18, 22, 36, 255]);
    chart.stroke_rect(lx, ly, lw, lh, [68, 86, 118, 255]);
    // Highlight drought window (ticks 600..680)
    let dx0 = lx + (600 * lw) / 1200;
    let dx1 = lx + (680 * lw) / 1200;
    chart.fill_rect(dx0, ly + 1, dx1 - dx0, lh - 2, [110, 42, 42, 65]);
    chart.draw_text(dx0 + 2, ly + 6, "DROUGHT", 1, [244, 152, 152, 255]);

    type SeriesSpec = (&'static str, [u8; 4], fn(&eidolith_ethelia::ecosystem_sim::EcosystemEpochSample) -> f32);
    let series: [SeriesSpec; 5] = [
        ("FLORA", [96, 212, 108, 255], |s| s.flora_biomass / 120.0),
        ("FUNGI", [186, 112, 248, 255], |s| s.fungi_biomass / 120.0),
        ("POLLINATOR", [248, 218, 96, 255], |s| s.pollinator_pop / 60.0),
        ("HERBIVORE", [112, 224, 236, 255], |s| s.herbivore_pop / 60.0),
        ("PREDATOR", [246, 106, 116, 255], |s| s.predator_pop / 20.0),
    ];
    let n = world.history.len().max(2);
    for (si, &(lbl, col, getter)) in series.iter().enumerate() {
        for i in 1..world.history.len() {
            let x0 = lx + (i - 1) * lw / (n - 1);
            let x1 = lx + i * lw / (n - 1);
            let y0 = ly + lh - 6 - (getter(&world.history[i - 1]).clamp(0.0, 1.0) * (lh - 16) as f32) as usize;
            let y1 = ly + lh - 6 - (getter(&world.history[i]).clamp(0.0, 1.0) * (lh - 16) as f32) as usize;
            chart.draw_thick_line(x0 as i32, y0 as i32, x1 as i32, y1 as i32, 1, col);
        }
        chart.fill_rect(lx + si * 94, ly + lh + 10, 10, 8, col);
        chart.draw_text(lx + si * 94 + 14, ly + lh + 10, lbl, 1, [212, 228, 244, 255]);
    }

    // Right plot: Divergent Individual Visitor Trust Arcs (Visits 0..7)
    let rx = 538usize;
    let rw = 316usize;
    chart.fill_rect(rx, ly, rw, lh, [18, 22, 36, 255]);
    chart.stroke_rect(rx, ly, rw, lh, [68, 86, 118, 255]);
    let zero_y = (ly + lh / 2) as i32;
    chart.draw_line(rx as i32, zero_y, (rx + rw) as i32, zero_y, [72, 84, 110, 255]);
    chart.draw_text(rx + 8, ly + 8, "MNEMOSYNE TRUST (-1..+1)", 1, [142, 240, 226, 255]);
    let trust_cols = [[96u8, 242, 224, 255], [244, 206, 108, 255], [224, 116, 152, 255]];
    let trust_lbls = ["CURIOUS INDIVIDUAL", "BALANCED INDIVIDUAL", "SHY/CAUTIOUS INDIV"];
    for (ti, hist) in trust_hist.iter().enumerate() {
        for v in 1..hist.len() {
            let x0 = rx + 18 + (v - 1) * (rw - 36) / 7;
            let x1 = rx + 18 + v * (rw - 36) / 7;
            let y0 = (ly + lh - 18) as f32 - ((hist[v - 1] + 1.0) * 0.5) * (lh - 40) as f32;
            let y1 = (ly + lh - 18) as f32 - ((hist[v] + 1.0) * 0.5) * (lh - 40) as f32;
            chart.draw_thick_line(x0 as i32, y0 as i32, x1 as i32, y1 as i32, 1, trust_cols[ti]);
            chart.fill_circle(x1 as i32, y1 as i32, 2, trust_cols[ti]);
        }
        chart.fill_rect(rx + 6, ly + lh + 10 + ti * 13, 10, 8, trust_cols[ti]);
        chart.draw_text(rx + 20, ly + lh + 10 + ti * 13, &format!("{} -> {}", trust_lbls[ti], final_stages[ti].2.name().to_ascii_uppercase()), 1, [218, 228, 242, 255]);
    }
    write_png_compressed(&chart, &assets_dir.join("demo_d_terrarium_ecology_and_trust.png")).expect("write chart");

    let report = format!(
        "{{\n  \"schema\": \"ethelia.terrarium_report.v1\",\n  \"generator\": \"{}\",\n  \"ticks_simulated\": 1200,\n  \"lod_fold_unfold_exact\": true,\n  \"state_digest\": \"{:016x}\",\n  \"cortex_tracked_memory_bytes\": {},\n  \"final_flora_biomass\": {:.2},\n  \"final_fungi_biomass\": {:.2},\n  \"final_herbivore_pop\": {:.2},\n  \"final_predator_pop\": {:.2},\n  \"trust_outcomes\": [\n    {{\"profile\": \"curious\", \"trust\": {:.3}, \"stage\": \"{}\"}},\n    {{\"profile\": \"balanced\", \"trust\": {:.3}, \"stage\": \"{}\"}},\n    {{\"profile\": \"shy\", \"trust\": {:.3}, \"stage\": \"{}\"}}\n  ]\n}}\n",
        eidolith_ethelia::ETHELIA_VERSION,
        world.state_digest(),
        cog.tracked_memory_bytes(),
        world.flora_biomass,
        world.fungi_biomass,
        world.herbivore_pop,
        world.predator_pop,
        final_stages[0].1, final_stages[0].2.name(),
        final_stages[1].1, final_stages[1].2.name(),
        final_stages[2].1, final_stages[2].2.name(),
    );
    fs::write(evidence_dir.join("demo_d_terrarium_report.json"), report).expect("write report");
    println!(
        "DEMO_D_LIVING_TERRARIUM_PASS ticks=1200 lod_exact=true digest={:016x} curious_stage={} shy_stage={}",
        world.state_digest(),
        final_stages[0].2.name(),
        final_stages[2].2.name()
    );
}
