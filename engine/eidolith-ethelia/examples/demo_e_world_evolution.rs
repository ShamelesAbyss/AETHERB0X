//! Demonstration E — The Evolution of a World
//! Evolves one shared ancestral species across 4 distinct fictional biomes
//! over 40 generations using real `eidolith::hereditas::recombine_v1` bounded
//! integer inheritance, selection, and mutation — rendering the Generation-0
//! Founder beside the 4 divergent Generation-40 regional subspecies + curves.

use eidolith::hereditas::{recombine_v1, ProbabilityQ16, ReproductionKey, TraitRule};
use eidolith_ethelia::anatomy::build_organism_sdf;
use eidolith_ethelia::blueprint::{
    CreatureBlueprint, DevelopmentalStage, DiscoveryTuning, ExpressedOrganism, RegionalEnvironment,
};
use eidolith_ethelia::chroma_bio::{bake_creature_ortho, generate_bio_palette};
use eidolith_ethelia::locomotion::{evaluate_creature_pose, CreatureClip};
use eidolith_ethelia::png_fast::write_png_compressed;
use eidolith_ethelia::taxonomy::{BodyPlan, EtheliaSeedKey, KingdomId};
use eidolith_prometheus::iconograph::BakeConfig;
use eidolith_prometheus::math::{clamp, lerp, SeedRng};
use eidolith_prometheus::png::ImageRgba;
use std::env;
use std::fs;
use std::path::PathBuf;

// 6 abstract digital traits [0..1000]:
// 0: scale, 1: limb_length, 2: bioluminescence, 3: thermal_opt (0=-20C, 1000=60C), 4: primary_hue (0..360), 5: caution
fn evolve_biome(
    founder: [u16; 6],
    target: [f32; 6],
    seed: u64,
    generations: usize,
) -> ([u16; 6], Vec<[f32; 6]>) {
    let pop_size = 36usize;
    let mut pop = vec![founder; pop_size];
    let rule = TraitRule {
        min: 0,
        max: 1000,
        inherit_a: ProbabilityQ16::HALF,
        mutation: ProbabilityQ16::from_raw(28_000).unwrap(),
        max_delta: 48,
    };
    let rules = [rule; 6];
    let mut rng = SeedRng::new(seed);
    let mut means = Vec::with_capacity(generations + 1);

    for gen in 0..=generations {
        let mut m = [0.0f32; 6];
        for ind in &pop {
            for t in 0..6 {
                m[t] += f32::from(ind[t]) / pop_size as f32;
            }
        }
        means.push(m);
        if gen == generations {
            break;
        }

        // Fitness selection toward regional environmental optimum
        let mut scored: Vec<(f32, [u16; 6])> = pop
            .iter()
            .map(|&ind| {
                let mut dist_sq = 0.0f32;
                for t in 0..6 {
                    let d = (f32::from(ind[t]) - target[t]) / 1000.0;
                    dist_sq += d * d;
                }
                (-dist_sq, ind)
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        let survivors: Vec<[u16; 6]> = scored.iter().take(12).map(|x| x.1).collect();

        let mut next = Vec::with_capacity(pop_size);
        for child_i in 0..pop_size {
            let pa = survivors[(rng.next_u64() as usize) % survivors.len()];
            let pb = survivors[(rng.next_u64() as usize) % survivors.len()];
            let off = recombine_v1(
                &pa,
                &pb,
                &rules,
                ReproductionKey {
                    world_seed: seed,
                    birth_ordinal: (gen as u64) * 1000 + child_i as u64,
                },
            )
            .expect("valid hereditas recombine");
            next.push(off.values);
        }
        pop = next;
    }

    let final_m = *means.last().unwrap();
    let best = [
        final_m[0].round() as u16,
        final_m[1].round() as u16,
        final_m[2].round() as u16,
        final_m[3].round() as u16,
        final_m[4].round() as u16,
        final_m[5].round() as u16,
    ];
    (best, means)
}

fn render_variant(label_seed: u32, k: KingdomId, traits: [u16; 6], size: usize) -> ImageRgba {
    let key = EtheliaSeedKey::for_species(2026_5555, 0, 0, label_seed);
    let bp = CreatureBlueprint::generate(key, k, BodyPlan::CervidQuadruped, DevelopmentalStage::MatureAdult, RegionalEnvironment::default(), DiscoveryTuning::default(), None);
    let mut org = ExpressedOrganism::from_blueprint(bp);
    org.body_scale = lerp(0.55, 1.45, f32::from(traits[0]) / 1000.0);
    org.limb_length = lerp(0.68, 1.42, f32::from(traits[1]) / 1000.0);
    org.bioluminescence = clamp(f32::from(traits[2]) / 1000.0, 0.0, 1.0);
    org.hue_primary_deg = (f32::from(traits[4]) / 1000.0) * 360.0;
    org.hue_accent_deg = (org.hue_primary_deg + 142.0) % 360.0;
    let pal = generate_bio_palette(k, org.hue_primary_deg, org.hue_accent_deg, org.blueprint.affliction.as_ref());
    let pose = evaluate_creature_pose(&org, CreatureClip::Curious, 1);
    let sdf = build_organism_sdf(&org, &pal, &pose.hints, -0.45, pose.root_world_x);
    let (eye, target, span) = sdf.auto_camera(0.24);
    bake_creature_ortho(&sdf, &BakeConfig { width: size, height: size, supersample: 2, eye, target, world_width: span, world_height: span, ..BakeConfig::default() }, &pal).sprite
}

fn main() {
    let out_dir = PathBuf::from(env::args().nth(1).unwrap_or_else(|| "docs/ethelia".into()));
    let assets_dir = out_dir.join("assets");
    let evidence_dir = out_dir.join("evidence");
    fs::create_dir_all(&assets_dir).expect("assets");
    fs::create_dir_all(&evidence_dir).expect("evidence");

    let founder: [u16; 6] = [500, 500, 220, 480, 340, 500];
    let biomes: [(&str, KingdomId, [f32; 6], [u8; 4]); 4] = [
        ("VERDANT BASIN", KingdomId::VerdantWoodlands, [520.0, 620.0, 180.0, 490.0, 345.0, 420.0], [98, 214, 112, 255]),
        ("CRYSTAL ABYSS", KingdomId::CrystallineCaverns, [420.0, 460.0, 920.0, 200.0, 565.0, 660.0], [96, 226, 248, 255]),
        ("VOLCANIC CALDERA", KingdomId::VolcanicExtreme, [760.0, 420.0, 740.0, 860.0, 42.0, 260.0], [248, 128, 72, 255]),
        ("TWILIGHT MIRE", KingdomId::CorruptedAfflicted, [600.0, 780.0, 880.0, 380.0, 825.0, 740.0], [218, 108, 248, 255]),
    ];

    let founder_spr = render_variant(0, KingdomId::VerdantWoodlands, founder, 56);
    let mut sheet = ImageRgba::new(860, 410, [12, 14, 22, 255]);
    sheet.draw_text(16, 16, "DEMO E: EVOLUTION OF A WORLD (40 GENERATIONS VIA HEREDITAS V1)", 1, [244, 222, 146, 255]);

    // Top row: Founder -> 4 diverged regional subspecies
    sheet.fill_rect(14, 42, 140, 152, [22, 24, 38, 255]);
    sheet.stroke_rect(14, 42, 140, 152, [242, 218, 134, 255]);
    sheet.blit_scaled(28, 52, &founder_spr, 2);
    sheet.draw_text(22, 170, "GEN 0 FOUNDER", 1, [244, 228, 178, 255]);
    sheet.draw_text(22, 181, "THERMAL: +18C", 1, [168, 194, 218, 255]);

    let mut json_biomes = Vec::new();
    let mut all_curves = Vec::new();
    for (bi, &(name, k, target, col)) in biomes.iter().enumerate() {
        let (evolved, curves) = evolve_biome(founder, target, 2026_5555 + bi as u64 * 97, 40);
        let spr = render_variant(bi as u32 + 1, k, evolved, 56);
        let px = 178 + bi * 166;
        sheet.fill_rect(px, 42, 156, 152, [20, 22, 36, 255]);
        sheet.stroke_rect(px, 42, 156, 152, col);
        sheet.blit_scaled((px + 22) as i32, 52, &spr, 2);
        sheet.draw_text(px + 10, 170, name, 1, col);
        let temp_c = lerp(-20.0, 60.0, f32::from(evolved[3]) / 1000.0);
        sheet.draw_text(px + 10, 181, &format!("G40 T:{:+.0}C G:{:.0}%", temp_c, f32::from(evolved[2]) / 10.0), 1, [212, 228, 242, 255]);
        sheet.draw_line(156, 118, px as i32, 118, [82, 96, 128, 120]);
        json_biomes.push(format!(
            "    {{\"biome\": \"{}\", \"thermal_opt_c\": {:.1}, \"bioluminescence\": {:.3}, \"limb_length_gene\": {}, \"hue_deg\": {:.1}}}",
            name, temp_c, f32::from(evolved[2]) / 1000.0, evolved[1], f32::from(evolved[4]) * 0.36
        ));
        all_curves.push((name, col, curves));
    }

    // Bottom plots: Thermal Optimum Divergence (left) & Bioluminescence Divergence (right)
    let draw_plot = |img: &mut ImageRgba, ox: usize, title: &str, trait_idx: usize| {
        let pw = 398usize;
        let ph = 158usize;
        img.fill_rect(ox, 214, pw, ph, [18, 21, 34, 255]);
        img.stroke_rect(ox, 214, pw, ph, [68, 86, 118, 255]);
        img.draw_text(ox + 10, 222, title, 1, [118, 240, 224, 255]);
        for &(name, col, ref curves) in &all_curves {
            let _ = name;
            for g in 1..curves.len() {
                let x0 = ox + 16 + ((g - 1) * (pw - 32)) / 40;
                let x1 = ox + 16 + (g * (pw - 32)) / 40;
                let y0 = 214 + ph - 14 - ((curves[g - 1][trait_idx] / 1000.0) * (ph - 38) as f32) as usize;
                let y1 = 214 + ph - 14 - ((curves[g][trait_idx] / 1000.0) * (ph - 38) as f32) as usize;
                img.draw_thick_line(x0 as i32, y0 as i32, x1 as i32, y1 as i32, 1, col);
            }
        }
        img.draw_text(ox + 16, 380, "GEN 0", 1, [168, 188, 212, 255]);
        img.draw_text(ox + pw - 52, 380, "GEN 40", 1, [168, 188, 212, 255]);
    };
    draw_plot(&mut sheet, 14, "THERMAL OPTIMUM DIVERGENCE (-20C..+60C)", 3);
    draw_plot(&mut sheet, 444, "BIOLUMINESCENCE ADAPTATION (0%..100%)", 2);
    write_png_compressed(&sheet, &assets_dir.join("demo_e_world_evolution_speciation.png")).expect("write evolution");

    let json = format!(
        "{{\n  \"schema\": \"ethelia.evolution_report.v1\",\n  \"generator\": \"{}\",\n  \"generations\": 40,\n  \"population_per_biome\": 36,\n  \"biomes\": [\n{}\n  ]\n}}\n",
        eidolith_ethelia::ETHELIA_VERSION,
        json_biomes.join(",\n")
    );
    fs::write(evidence_dir.join("demo_e_world_evolution_report.json"), json).expect("write report");
    println!("DEMO_E_WORLD_EVOLUTION_PASS generations=40 biomes=4");
}
