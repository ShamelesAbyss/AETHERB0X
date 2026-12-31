//! Operation Ethelia v0.8.0 — Ascension Runtime & Qualification Benchmarks.
//! Measures real host throughput across lossless `ETH1` v2 encode/decode, pure-Rust
//! PNG encode/decode, `SharedSpeciesTemplate` vs full SDF bake, portable package
//! baking + independent validation, population scaling (`100 / 1,000 / 10,000`)
//! across `L0–L3`, `AEGIS` profile ceilings, and `ORACLE` overhead + exact parity.
//! Explicitly marks physical `Pixel 10 Pro Fold` telemetry as `UNMEASURED`.

use eidolith::aegis_governor::AegisProfile;
use eidolith_ethelia::anatomy::build_organism_sdf;
use eidolith_ethelia::blueprint::{
    CreatureBlueprint, DevelopmentalStage, ExpressedOrganism, ETH1_RECORD_BYTES,
};
use eidolith_ethelia::chroma_bio::{bake_creature_ortho, generate_bio_palette};
use eidolith_ethelia::ecosystem_sim::{EcosystemRegime, EtheliaEcosystemWorld, SimLodLevel};
use eidolith_ethelia::foundry::{
    bake_portable_creature_package, validate_portable_package, BakeTier, SharedSpeciesTemplate,
};
use eidolith_ethelia::locomotion::{evaluate_creature_pose, CreatureClip};
use eidolith_ethelia::png_fast::{decode_rgba_png, encode_rgba_png_compressed};
use eidolith_ethelia::taxonomy::{BodyPlan, KingdomId};
use eidolith_prometheus::iconograph::BakeConfig;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let out_dir = PathBuf::from(env::args().nth(1).unwrap_or_else(|| "docs/ethelia/evidence".into()));
    fs::create_dir_all(&out_dir).expect("mkdir");

    // 1. ETH1 v2 lossless encode & decode throughput (10,000 records)
    let n_eth = 10_000usize;
    let bps: Vec<CreatureBlueprint> = (0..n_eth)
        .map(|i| CreatureBlueprint::from_seed(2026_0800, i as u32, 0))
        .collect();
    let t0 = Instant::now();
    let encoded: Vec<Vec<u8>> = bps.iter().map(CreatureBlueprint::to_compact_bytes).collect();
    let eth_enc_s = t0.elapsed().as_secs_f64();

    let t1 = Instant::now();
    let mut eth_ok = 0usize;
    for (orig, raw) in bps.iter().zip(&encoded) {
        let dec = CreatureBlueprint::from_compact_bytes(raw).expect("decode ETH1");
        assert_eq!(&dec, orig);
        eth_ok += 1;
    }
    let eth_dec_s = t1.elapsed().as_secs_f64();

    // 2. Full 3D SDF raymarch bake vs SharedSpeciesTemplate OKLab instancing
    let org = ExpressedOrganism::from_seed_kingdom_plan(
        2026_0800,
        42,
        KingdomId::BioluminescentFungal,
        BodyPlan::MyceloidBiped,
        DevelopmentalStage::MatureAdult,
    );
    let pal = generate_bio_palette(org.blueprint.kingdom, org.hue_primary_deg, org.hue_accent_deg, None);
    let pose = evaluate_creature_pose(&org, CreatureClip::Idle, 0);
    let sdf = build_organism_sdf(&org, &pal, &pose.hints, -0.35, pose.root_world_x);
    let (eye, target, span) = sdf.auto_camera(0.24);
    let cfg = BakeConfig {
        width: 48,
        height: 48,
        supersample: 1,
        eye,
        target,
        world_width: span,
        world_height: span,
        glow_enabled: true,
        ..BakeConfig::default()
    };

    let t_bake = Instant::now();
    let mut base_sprite = None;
    for _ in 0..20 {
        base_sprite = Some(bake_creature_ortho(&sdf, &cfg, &pal).sprite);
    }
    let bake_ms_each = t_bake.elapsed().as_secs_f64() * 1000.0 / 20.0;
    let base_sprite = base_sprite.unwrap();

    let tpl = SharedSpeciesTemplate::from_baked(
        org.blueprint.names.species_code.clone(),
        base_sprite.clone(),
        org.hue_primary_deg,
    );
    let t_tpl = Instant::now();
    for i in 0..200 {
        let _ = tpl.instantiate_variant((i as f32 * 1.8) % 360.0, 0.2);
    }
    let tpl_ms_each = t_tpl.elapsed().as_secs_f64() * 1000.0 / 200.0;
    let tpl_speedup = bake_ms_each / tpl_ms_each.max(1e-6);

    // 3. PNG encode & decode speed + pixel-exact round-trip
    let t_penc = Instant::now();
    let png = encode_rgba_png_compressed(&base_sprite);
    let png_enc_ms = t_penc.elapsed().as_secs_f64() * 1000.0;
    let t_pdec = Instant::now();
    let decoded_png = decode_rgba_png(&png).expect("decode PNG");
    let png_dec_ms = t_pdec.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(decoded_png, base_sprite);

    // 4. Portable creature package bake + independent validation timing
    let pkg_dir = env::temp_dir().join("eidolith-v080-bench-pkg");
    let _ = fs::remove_dir_all(&pkg_dir);
    let t_pbake = Instant::now();
    let summary = bake_portable_creature_package(&org, &pkg_dir, BakeTier::MobileCompact)
        .expect("bake mobile package");
    let pkg_bake_ms = t_pbake.elapsed().as_secs_f64() * 1000.0;
    let t_pval = Instant::now();
    let val = validate_portable_package(&pkg_dir).expect("validate mobile package");
    let pkg_val_ms = t_pval.elapsed().as_secs_f64() * 1000.0;
    let _ = fs::remove_dir_all(&pkg_dir);

    // 5. Population scaling across LOD levels (100 / 1,000 / 10,000 ticks @ Balanced, plus AEGIS profiles)
    let mut eco_results = Vec::new();
    for &ticks in &[100usize, 1_000, 10_000] {
        let mut w_on = EtheliaEcosystemWorld::with_config(2026_0800, AegisProfile::Balanced, EcosystemRegime::Normal, true);
        let t_on = Instant::now();
        for _ in 0..ticks {
            w_on.step_tick();
        }
        let us_on = t_on.elapsed().as_micros() as f64;

        let mut w_off = EtheliaEcosystemWorld::with_config(2026_0800, AegisProfile::Balanced, EcosystemRegime::Normal, false);
        let t_off = Instant::now();
        for _ in 0..ticks {
            w_off.step_tick();
        }
        let us_off = t_off.elapsed().as_micros() as f64;
        assert_eq!(w_on.state_digest(), w_off.state_digest(), "ORACLE read-only parity");
        eco_results.push(format!(
            "    {{\"ticks\": {ticks}, \"oracle_on_us\": {us_on:.1}, \"oracle_off_us\": {us_off:.1}, \"us_per_tick_on\": {:.3}, \"us_per_tick_off\": {:.3}, \"digest_parity\": true}}",
            us_on / ticks as f64,
            us_off / ticks as f64
        ));
    }

    // 6. LOD memory footprint comparison (L0 aggregate vs L2 active)
    let mut w_lod = EtheliaEcosystemWorld::new(2026_0800, AegisProfile::Efficiency);
    let l2_count = w_lod.active_entities.len();
    w_lod.transition_lod(SimLodLevel::Level0Dormant);
    let l0_vault = w_lod.identity_vault.len();
    let l0_buckets = w_lod.aggregate_counts.len();

    let report = format!(
        "{{\n  \"schema\": \"ethelia.ascension_benchmarks.v1\",\n  \"generator\": \"{}\",\n  \"physical_pixel_10_pro_fold\": \"UNMEASURED\",\n  \"eth1_record_bytes\": {},\n  \"eth1_verified_roundtrips\": {},\n  \"eth1_encode_per_sec\": {:.0},\n  \"eth1_decode_per_sec\": {:.0},\n  \"sdf_bake_48x48_ms\": {:.3},\n  \"shared_template_variant_48x48_ms\": {:.4},\n  \"shared_template_speedup_x\": {:.1},\n  \"png_48x48_bytes\": {},\n  \"png_encode_ms\": {:.3},\n  \"png_decode_ms\": {:.3},\n  \"mobile_package_bake_ms\": {:.2},\n  \"mobile_package_validate_ms\": {:.2},\n  \"mobile_package_frames\": {},\n  \"mobile_package_verified_files\": {},\n  \"aegis_efficiency_max_particles\": {},\n  \"aegis_balanced_max_particles\": {},\n  \"aegis_performance_max_particles\": {},\n  \"aegis_overdrive_max_particles\": {},\n  \"lod_l2_active_entities\": {},\n  \"lod_l0_aggregate_buckets\": {},\n  \"lod_l0_vault_preserved\": {},\n  \"ecosystem_scaling\": [\n{}\n  ]\n}}\n",
        eidolith_ethelia::ETHELIA_VERSION,
        ETH1_RECORD_BYTES,
        eth_ok,
        n_eth as f64 / eth_enc_s.max(1e-6),
        n_eth as f64 / eth_dec_s.max(1e-6),
        bake_ms_each,
        tpl_ms_each,
        tpl_speedup,
        png.len(),
        png_enc_ms,
        png_dec_ms,
        pkg_bake_ms,
        pkg_val_ms,
        summary.frame_count,
        val.verified_files,
        AegisProfile::Efficiency.ceilings().max_particles,
        AegisProfile::Balanced.ceilings().max_particles,
        AegisProfile::Performance.ceilings().max_particles,
        AegisProfile::Overdrive.ceilings().max_particles,
        l2_count,
        l0_buckets,
        l0_vault,
        eco_results.join(",\n")
    );
    fs::write(out_dir.join("ascension_benchmarks.json"), &report).expect("write benchmarks");
    println!(
        "ASCENSION_BENCHMARKS_PASS eth1_enc={:.0}/s eth1_dec={:.0}/s tpl_speedup={:.1}x pkg_val_ms={:.2} pixel10=UNMEASURED",
        n_eth as f64 / eth_enc_s.max(1e-6),
        n_eth as f64 / eth_dec_s.max(1e-6),
        tpl_speedup,
        pkg_val_ms
    );
}
