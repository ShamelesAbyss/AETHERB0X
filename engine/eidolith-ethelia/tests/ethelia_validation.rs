//! Comprehensive quality assurance & computational integrity suite for
//! Operation Ethelia v0.8.0 (Ascension hardening).

use eidolith::aegis_governor::AegisProfile;
use eidolith::hereditas::{recombine_v1, CrossoverMode, GeneValue, MutationPolicy, ProbabilityQ16, ReproductionKey, TraitRule};
use eidolith::nexus::crc32_ieee;
use eidolith::parallel::{map_indexed_deterministic, ParallelConfig};
use eidolith_ethelia::anatomy::build_organism_sdf;
use eidolith_ethelia::behavior::{CognitiveCompanionSim, PersonalityVector, RelationshipStage};
use eidolith_ethelia::bio_sonora::{synthesize_creature_voice, VoiceCallKind};
use eidolith_ethelia::blueprint::{
    ethelia_genome_schema, AfflictionProfile, CreatureBlueprint, DevelopmentalStage, DietKind,
    DiscoveryTuning, ExpressedOrganism, RegionalEnvironment, ETH1_RECORD_BYTES,
};
use eidolith_ethelia::chroma_bio::{bake_creature_ortho, evaluate_aesthetics, generate_bio_palette};
use eidolith_ethelia::ecosystem_sim::{EcosystemRegime, EtheliaEcosystemWorld, SimLodLevel};
use eidolith_ethelia::error::EtheliaError;
use eidolith_ethelia::foundry::{
    bake_portable_creature_package, validate_portable_package, BakeTier, SharedSpeciesTemplate,
};
use eidolith_ethelia::locomotion::{
    evaluate_creature_pose, validate_creature_locomotion, verify_skeleton_geometry_attachment,
    CreatureClip,
};
use eidolith_ethelia::png_fast::{decode_rgba_png, encode_rgba_png_compressed, MAX_PNG_DIM};
use eidolith_ethelia::taxonomy::{BodyPlan, EtheliaSeedKey, EtheliaStreams, KingdomId, StreamDomain};
use eidolith_prometheus::iconograph::BakeConfig;
use eidolith_prometheus::png::{crc32, ImageRgba};
use std::env;
use std::fs;

#[test]
fn domain_streams_are_isolated() {
    let key = EtheliaSeedKey::for_species(987654321, -4, 7, 13);
    let streams = EtheliaStreams::new(key);
    let mut morph_a = streams.stream(StreamDomain::Morphology);
    let mut beh_a = streams.stream(StreamDomain::BehaviorCortex);
    let vals_m_a: Vec<u64> = (0..8).map(|_| morph_a.next_u64()).collect();
    let vals_b_a: Vec<u64> = (0..8).map(|_| beh_a.next_u64()).collect();

    let mut cos = streams.stream(StreamDomain::CosmeticDetail);
    let mut aud = streams.stream(StreamDomain::AudioSonora);
    for _ in 0..1000 {
        let _ = cos.next_u64();
        let _ = aud.next_u64();
    }

    let mut morph_b = streams.stream(StreamDomain::Morphology);
    let mut beh_b = streams.stream(StreamDomain::BehaviorCortex);
    let vals_m_b: Vec<u64> = (0..8).map(|_| morph_b.next_u64()).collect();
    let vals_b_b: Vec<u64> = (0..8).map(|_| beh_b.next_u64()).collect();
    assert_eq!(vals_m_a, vals_m_b);
    assert_eq!(vals_b_a, vals_b_b);
}

#[test]
fn hereditas_schema_valid_and_recombine_v1_v2_work() {
    let schema = ethelia_genome_schema();
    schema.validate().expect("32-gene Ethelia schema must validate");
    assert_eq!(schema.genes.len(), 32);

    let a = CreatureBlueprint::from_seed(111, 1, 0);
    let b = CreatureBlueprint::from_seed(111, 2, 0);
    assert!(a.genome.validate(&schema).is_ok());
    assert!(b.genome.validate(&schema).is_ok());

    // Quantized [0..=1000] compatibility bridge to hereditas::recombine_v1
    let ua = a.to_hereditas_u16();
    let ub = b.to_hereditas_u16();
    let rule = TraitRule {
        min: 0,
        max: 1000,
        inherit_a: ProbabilityQ16::HALF,
        mutation: ProbabilityQ16::from_raw(12_000).unwrap(),
        max_delta: 40,
    };
    let child_v1 = recombine_v1(&ua, &ub, &[rule; 32], ReproductionKey { world_seed: 111, birth_ordinal: 99 })
        .expect("recombine_v1 must succeed on Ethelia genes");
    assert!(child_v1.values.iter().all(|&v| v <= 1000));

    // Lossless HEREDITAS v2 sexual recombination preserving exact f32 genes & lineage
    let child_key = EtheliaSeedKey::for_species(111, 0, 0, 100).for_individual(1);
    let child_v2 = CreatureBlueprint::recombine_v2(
        &a,
        &b,
        child_key,
        DevelopmentalStage::Hatchling,
        CrossoverMode::Uniform,
        MutationPolicy::default(),
        99,
    )
    .expect("recombine_v2 must succeed");
    assert_eq!(child_v2.genome.generation, 1);
    assert_eq!(child_v2.genome.parent_a, Some(a.genome.lineage_id));
    assert_eq!(child_v2.genome.parent_b, Some(b.genome.lineage_id));
    let raw = child_v2.to_compact_bytes();
    let round = CreatureBlueprint::from_compact_bytes(&raw).expect("ETH1 round-trip child");
    assert_eq!(round, child_v2);
}

#[test]
fn eth1_lossless_roundtrip_and_malformed_rejection() {
    for (i, &k) in KingdomId::ALL.iter().enumerate() {
        for &p in &BodyPlan::ALL[i..i + 1] {
            let st = DevelopmentalStage::ALL[i % DevelopmentalStage::ALL.len()];
            let aff = match i % 4 {
                1 => Some(AfflictionProfile::PRISM_BLIGHT),
                2 => Some(AfflictionProfile::HOLLOW_MIRE),
                3 => Some(AfflictionProfile::SPORE_OVERBLOOM),
                _ => None,
            };
            let key = EtheliaSeedKey::for_species(0xCAFE_BABE, -(i as i32), i as i32, i as u32);
            let bp = CreatureBlueprint::generate(
                key,
                k,
                p,
                st,
                RegionalEnvironment { temp_c: 32.5, moisture: 0.77, light_level: 0.31, crystal_density: 0.62, gravity_g: 1.25 },
                DiscoveryTuning::default(),
                aff,
            );
            let bytes = bp.to_compact_bytes();
            assert_eq!(bytes.len(), ETH1_RECORD_BYTES);
            let decoded = CreatureBlueprint::from_compact_bytes(&bytes).expect("ETH1 decode");
            assert_eq!(decoded, bp);
        }
    }

    // Malformed / tampered input rejection
    let sample = CreatureBlueprint::from_seed(42, 7, 3).to_compact_bytes();

    // 1. Truncated & oversized
    assert!(matches!(
        CreatureBlueprint::from_compact_bytes(&sample[..100]),
        Err(EtheliaError::InvalidLength { .. })
    ));
    let mut big = sample.clone();
    big.push(0);
    assert!(matches!(
        CreatureBlueprint::from_compact_bytes(&big),
        Err(EtheliaError::InvalidLength { .. })
    ));

    // 2. Bad magic
    let mut bad_magic = sample.clone();
    bad_magic[0] = b'X';
    assert!(matches!(
        CreatureBlueprint::from_compact_bytes(&bad_magic),
        Err(EtheliaError::InvalidMagic { .. })
    ));

    // 3. Wrong binary version
    let mut bad_ver = sample.clone();
    bad_ver[4] = 99;
    assert!(matches!(
        CreatureBlueprint::from_compact_bytes(&bad_ver),
        Err(EtheliaError::UnsupportedVersion { .. })
    ));

    // 4. Corrupted CRC-32
    let mut bad_crc = sample.clone();
    bad_crc[100] ^= 0x01;
    assert!(matches!(
        CreatureBlueprint::from_compact_bytes(&bad_crc),
        Err(EtheliaError::ChecksumMismatch { .. })
    ));

    // 5. Invalid kingdom discriminant (with recomputed CRC)
    let mut bad_k = sample.clone();
    bad_k[8] = 250;
    let c = crc32_ieee(&bad_k[..ETH1_RECORD_BYTES - 4]);
    bad_k[ETH1_RECORD_BYTES - 4..].copy_from_slice(&c.to_le_bytes());
    assert!(matches!(
        CreatureBlueprint::from_compact_bytes(&bad_k),
        Err(EtheliaError::InvalidDiscriminant { field: "kingdom", .. })
    ));

    // 6. NaN gene payload (with recomputed CRC)
    let mut bad_nan = sample.clone();
    bad_nan[96..100].copy_from_slice(&f32::NAN.to_bits().to_le_bytes());
    let c2 = crc32_ieee(&bad_nan[..ETH1_RECORD_BYTES - 4]);
    bad_nan[ETH1_RECORD_BYTES - 4..].copy_from_slice(&c2.to_le_bytes());
    assert!(matches!(
        CreatureBlueprint::from_compact_bytes(&bad_nan),
        Err(EtheliaError::InvalidGeneValue { index: 0, .. })
    ));

    // 7. Out-of-range categorical gene (with recomputed CRC)
    let mut bad_cat = sample.clone();
    bad_cat[96 + 6 * 4..96 + 7 * 4].copy_from_slice(&99u32.to_le_bytes());
    let c3 = crc32_ieee(&bad_cat[..ETH1_RECORD_BYTES - 4]);
    bad_cat[ETH1_RECORD_BYTES - 4..].copy_from_slice(&c3.to_le_bytes());
    assert!(matches!(
        CreatureBlueprint::from_compact_bytes(&bad_cat),
        Err(EtheliaError::InvalidGeneValue { index: 6, .. })
    ));
}

#[test]
fn property_sweep_2000_seeds_all_kingdoms_and_bauplans() {
    for i in 0..2000u32 {
        let k = KingdomId::ALL[(i as usize) % KingdomId::ALL.len()];
        let p = BodyPlan::ALL[(i as usize) % BodyPlan::ALL.len()];
        let st = DevelopmentalStage::ALL[(i as usize) % DevelopmentalStage::ALL.len()];
        let key = EtheliaSeedKey::for_species(2026_0001, (i as i32) % 17 - 8, (i as i32) / 17, i);
        let aff = if i % 19 == 0 { Some(AfflictionProfile::PRISM_BLIGHT) } else { None };
        let bp = CreatureBlueprint::generate(key, k, p, st, RegionalEnvironment::default(), DiscoveryTuning::default(), aff);
        let org = ExpressedOrganism::from_blueprint(bp.clone());
        assert!(org.is_valid, "invalid organism at seed {i} ({k:?} / {p:?})");
        assert!(org.mass_kg > 0.0 && org.mass_kg.is_finite());
        assert!(org.stride_freq_hz > 0.0 && org.stride_freq_hz.is_finite());
        assert_eq!(bp.to_compact_bytes().len(), ETH1_RECORD_BYTES);
        let pose = evaluate_creature_pose(&org, CreatureClip::Walk, (i as usize) % 8);
        assert!(pose.ground_penetration_m <= 0.001, "ground pen at {i}: {}", pose.ground_penetration_m);
        assert!(pose.max_ik_reach_error_m <= 0.025, "IK reach err at {i}: {}", pose.max_ik_reach_error_m);
    }
}

#[test]
fn all_16_bauplans_x_7_stages_locomotion_and_sdf_attachment() {
    for &plan in &BodyPlan::ALL {
        for &stage in &DevelopmentalStage::ALL {
            let org = ExpressedOrganism::from_seed_kingdom_plan(
                42,
                7 + stage as u32,
                KingdomId::BioluminescentFungal,
                plan,
                stage,
            );
            let r = validate_creature_locomotion(&org, CreatureClip::Walk, 48.0 / 2.1, 1.5);
            assert!(r.pass, "locomotion failed for {plan:?} / {stage:?}: {r:?}");
            assert!(r.max_pin_drift_px < 0.15, "pin drift for {plan:?}/{stage:?}: {}", r.max_pin_drift_px);
            assert!(r.max_ik_reach_error_m <= 0.025, "reach err for {plan:?}/{stage:?}: {}", r.max_ik_reach_error_m);

            let attach = verify_skeleton_geometry_attachment(&org, CreatureClip::Walk, 2);
            assert!(attach <= 0.06, "detached geometry for {plan:?}/{stage:?}: {attach}");
        }
    }

    // Extreme limb proportions + affliction stress test
    let mut bp = CreatureBlueprint::from_seed(999, 5, 0);
    bp.plan = BodyPlan::OctopodArachnid;
    bp.affliction = Some(AfflictionProfile::HOLLOW_MIRE);
    bp.genome.values[3] = GeneValue::Numeric(1.75); // max limb length
    bp.genome.values[4] = GeneValue::Numeric(0.55); // min limb thickness
    bp.genome.values[1] = GeneValue::Numeric(1.85); // max elongation
    let org = ExpressedOrganism::from_blueprint(bp);
    let r = validate_creature_locomotion(&org, CreatureClip::Run, 48.0 / 2.1, 1.5);
    assert!(r.pass, "extreme octopod failed: {r:?}");
    assert!(verify_skeleton_geometry_attachment(&org, CreatureClip::Run, 3) <= 0.06);
}

#[test]
fn independent_png_decoder_roundtrip_and_malformed_rejection() {
    // 1. Round-trip compressed PNG (BTYPE = 01 + filters 0/1) across all 16 bauplans
    for (i, &plan) in BodyPlan::ALL.iter().enumerate() {
        let k = KingdomId::ALL[i % KingdomId::ALL.len()];
        let org = ExpressedOrganism::from_seed_kingdom_plan(777, i as u32, k, plan, DevelopmentalStage::MatureAdult);
        let pal = generate_bio_palette(k, org.hue_primary_deg, org.hue_accent_deg, org.blueprint.affliction.as_ref());
        let pose = evaluate_creature_pose(&org, CreatureClip::Idle, 0);
        let sdf = build_organism_sdf(&org, &pal, &pose.hints, -0.35, pose.root_world_x);
        let (eye, target, span) = sdf.auto_camera(0.24);
        let cfg_on = BakeConfig { width: 40, height: 40, supersample: 1, eye, target, world_width: span, world_height: span, glow_enabled: true, ..BakeConfig::default() };
        let cfg_off = BakeConfig { glow_enabled: false, ..cfg_on.clone() };
        let on = bake_creature_ortho(&sdf, &cfg_on, &pal).sprite;
        let off = bake_creature_ortho(&sdf, &cfg_off, &pal).sprite;
        let qa = evaluate_aesthetics(&on, &off, &pal);
        assert!(qa.pass, "aesthetic gate failed for {plan:?}: {qa:?}");
        assert_eq!(qa.orphan_pixels, 0, "orphan pixels found on {plan:?}");

        let png_comp = encode_rgba_png_compressed(&on);
        let decoded_comp = decode_rgba_png(&png_comp).expect("decode compressed PNG");
        assert_eq!(decoded_comp, on, "pixel mismatch on compressed PNG for {plan:?}");

        // 2. Also verify stored DEFLATE (BTYPE = 00) from eidolith-prometheus encoder
        let png_stored = on.encode_png();
        let decoded_stored = decode_rgba_png(&png_stored).expect("decode stored PNG");
        assert_eq!(decoded_stored, on, "pixel mismatch on stored PNG for {plan:?}");
    }

    // Malformed / oversized PNG rejection
    let sample_img = ImageRgba::new(8, 8, [12, 180, 220, 255]);
    let valid_png = encode_rgba_png_compressed(&sample_img);
    assert!(decode_rgba_png(b"not a png").is_err());

    let mut bad_crc = valid_png.clone();
    let last_idat_byte = bad_crc.len() - 13;
    bad_crc[last_idat_byte] ^= 0xFF;
    assert!(decode_rgba_png(&bad_crc).is_err());

    // Oversized IHDR dimensions (> MAX_PNG_DIM)
    let mut big_dim = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&((MAX_PNG_DIM as u32) + 1).to_be_bytes());
    ihdr.extend_from_slice(&8u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
    big_dim.extend_from_slice(&(ihdr.len() as u32).to_be_bytes());
    let mut td = b"IHDR".to_vec();
    td.extend_from_slice(&ihdr);
    let c = crc32(&td);
    big_dim.extend_from_slice(&td);
    big_dim.extend_from_slice(&c.to_be_bytes());
    assert!(matches!(
        decode_rgba_png(&big_dim),
        Err(EtheliaError::ResourceLimitExceeded { resource: "png_dimension", .. })
    ));
}

#[test]
fn portable_package_roundtrip_and_tamper_rejection() {
    let dir = env::temp_dir().join("eidolith-v080-pkg-test");
    let _ = fs::remove_dir_all(&dir);
    let org = ExpressedOrganism::from_seed_kingdom_plan(
        2026,
        33,
        KingdomId::BioluminescentFungal,
        BodyPlan::MyceloidBiped,
        DevelopmentalStage::MatureAdult,
    );
    let summary = bake_portable_creature_package(&org, &dir, BakeTier::MobileCompact)
        .expect("bake package");
    let rep = validate_portable_package(&dir).expect("validate valid package");
    assert_eq!(rep.species_code, summary.species_code);
    assert_eq!(rep.atlas_size, summary.atlas_size);
    assert_eq!(rep.verified_files, 6);
    assert!(rep.opaque_atlas_pixels > 0);
    assert!(rep.mesh_faces > 0);

    // Tamper with atlas.png -> must be rejected by SHA-256 verification
    let atlas_path = dir.join("atlas.png");
    let mut atlas_bytes = fs::read(&atlas_path).unwrap();
    atlas_bytes[20] ^= 0x55;
    fs::write(&atlas_path, atlas_bytes).unwrap();
    assert!(matches!(
        validate_portable_package(&dir),
        Err(EtheliaError::InvalidPackage(_))
    ));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn shared_species_template_produces_distinct_valid_variant() {
    let org = ExpressedOrganism::from_seed_kingdom_plan(55, 1, KingdomId::VerdantWoodlands, BodyPlan::MyceloidBiped, DevelopmentalStage::MatureAdult);
    let pal = generate_bio_palette(org.blueprint.kingdom, 120.0, 40.0, None);
    let pose = evaluate_creature_pose(&org, CreatureClip::Idle, 0);
    let sdf = build_organism_sdf(&org, &pal, &pose.hints, -0.35, pose.root_world_x);
    let (eye, target, span) = sdf.auto_camera(0.24);
    let base = bake_creature_ortho(&sdf, &BakeConfig { width: 40, height: 40, supersample: 1, eye, target, world_width: span, world_height: span, ..BakeConfig::default() }, &pal).sprite;
    let tpl = SharedSpeciesTemplate::from_baked("TEST".into(), base.clone(), 120.0);
    let var = tpl.instantiate_variant(290.0, 0.25);
    assert_ne!(base.data, var.data, "variant should differ perceptually from template");
}

#[test]
fn cortex_mnemosyne_trust_arc_diverges_by_personality() {
    let mut sim = CognitiveCompanionSim::new(2026);
    let curious = PersonalityVector {
        curiosity: 0.94, confidence: 0.70, caution: 0.14, playfulness: 0.90,
        sociability: 0.88, independence: 0.22, aggression: 0.04, patience: 0.75,
        territoriality: 0.12, loyalty: 0.92, fear: 0.12, boldness: 0.85,
        intelligence: 0.84, adaptability: 0.82, exploration: 0.90, resource_focus: 0.55,
    };
    let wary = PersonalityVector {
        curiosity: 0.24, confidence: 0.20, caution: 0.94, playfulness: 0.18,
        sociability: 0.20, independence: 0.90, aggression: 0.10, patience: 0.70,
        territoriality: 0.55, loyalty: 0.30, fear: 0.86, boldness: 0.18,
        intelligence: 0.72, adaptability: 0.38, exploration: 0.22, resource_focus: 0.60,
    };
    sim.add_individual(1, curious);
    sim.add_individual(2, wary);
    let mut last = Vec::new();
    for v in 0..7u64 {
        last = sim.record_visitor_encounter(v * 20, 42, true, v == 3);
    }
    assert_eq!(last[0].2, RelationshipStage::TrustedCompanion);
    assert!(last[0].1 > last[1].1 + 0.35, "curious and wary trust must diverge significantly");
    assert!(sim.tracked_memory_bytes() < 32_768, "MNEMOSYNE memory must remain compact");
}

#[test]
fn ecosystem_5000_ticks_no_floor_lod_conservation_and_oracle_parity() {
    let mut eco_on = EtheliaEcosystemWorld::with_config(8888, AegisProfile::Balanced, EcosystemRegime::Normal, true);
    let mut eco_off = EtheliaEcosystemWorld::with_config(8888, AegisProfile::Balanced, EcosystemRegime::Normal, false);
    let initial_named: Vec<u64> = eco_on.active_entities.iter().filter(|e| e.is_named_or_rare).map(|e| e.id).collect();
    let initial_total = eco_on.total_tracked_individuals();

    for t in 1..=5000 {
        eco_on.step_tick();
        eco_off.step_tick();
        if t == 500 {
            eco_on.transition_lod(SimLodLevel::Level0Dormant);
            eco_off.transition_lod(SimLodLevel::Level0Dormant);
            assert_eq!(eco_on.total_tracked_individuals(), initial_total);
            assert!(eco_on.active_entities.is_empty());
        }
        if t == 600 {
            eco_on.transition_lod(SimLodLevel::Level1RegionalEcology);
            eco_off.transition_lod(SimLodLevel::Level1RegionalEcology);
            assert_eq!(eco_on.total_tracked_individuals(), initial_total);
        }
        if t == 750 {
            eco_on.transition_lod(SimLodLevel::Level3FullArtistic);
            eco_off.transition_lod(SimLodLevel::Level3FullArtistic);
            assert_eq!(eco_on.total_tracked_individuals(), initial_total);
            let after_named: Vec<u64> = eco_on.active_entities.iter().filter(|e| e.is_named_or_rare).map(|e| e.id).collect();
            for nid in &initial_named {
                assert!(after_named.contains(nid), "named identity {nid} lost across LOD unfold");
            }
        }
        if t == 1500 {
            eco_on.transition_lod(SimLodLevel::Level2ActiveIndividuals);
            eco_off.transition_lod(SimLodLevel::Level2ActiveIndividuals);
            assert_eq!(eco_on.total_tracked_individuals(), initial_total);
        }
    }
    assert_eq!(eco_on.state_digest(), eco_off.state_digest(), "ORACLE disabled vs enabled parity failed");
    assert!(eco_on.oracle.total_recorded() > 0);
    assert_eq!(eco_off.oracle.total_recorded(), 0);
    assert!(eco_on.extinctions.is_empty(), "Normal 5000-tick run suffered unexpected extinction: {:?}", eco_on.extinctions);
}

#[test]
fn ecosystem_genuine_extinction_zero_resurrection_and_recolonization() {
    let mut eco = EtheliaEcosystemWorld::with_config(
        9090,
        AegisProfile::Balanced,
        EcosystemRegime::CatastrophicCollapse { start_tick: 10 },
        false,
    );
    for _ in 0..800 {
        eco.step_tick();
    }
    // Every producer, seed bank, and consumer must genuinely reach exact 0.0 (no artificial floors!)
    assert_eq!(eco.flora_biomass, 0.0);
    assert_eq!(eco.fungi_biomass, 0.0);
    assert_eq!(eco.flora_seed_bank, 0.0);
    assert_eq!(eco.fungi_spore_bank, 0.0);
    assert_eq!(eco.pollinator_pop, 0.0);
    assert_eq!(eco.herbivore_pop, 0.0);
    assert_eq!(eco.myco_pop, 0.0);
    assert_eq!(eco.lithovore_pop, 0.0);
    assert_eq!(eco.scavenger_pop, 0.0);
    assert_eq!(eco.predator_pop, 0.0);
    assert!(!eco.extinctions.is_empty());

    // Restore normal environment for 500 ticks: ZERO spontaneous resurrection allowed!
    eco.regime = EcosystemRegime::Normal;
    for _ in 0..500 {
        eco.step_tick();
    }
    assert_eq!(eco.flora_biomass, 0.0);
    assert_eq!(eco.fungi_biomass, 0.0);
    assert_eq!(eco.pollinator_pop, 0.0);
    assert_eq!(eco.herbivore_pop, 0.0);
    assert_eq!(eco.scavenger_pop, 0.0);
    assert_eq!(eco.predator_pop, 0.0);

    // Explicit biological recolonization succeeds & rejects invalid values
    assert!(eco.recolonize_from_neighbor(DietKind::Herbivore, 0.0, (1, 0)).is_err());
    assert!(eco.recolonize_from_neighbor(DietKind::Herbivore, f32::NAN, (1, 0)).is_err());
    let before_total = eco.total_tracked_individuals();
    let added = eco.recolonize_from_neighbor(DietKind::Herbivore, 6.0, (1, 0)).expect("valid immigration");
    assert_eq!(added, 6);
    assert_eq!(eco.herbivore_pop, 6.0);
    assert_eq!(eco.total_tracked_individuals(), before_total + 6);
    assert_eq!(eco.migrations.len(), 1);
}

#[test]
fn deterministic_parallel_parity_and_audio_synthesis() {
    let items: Vec<u32> = (0..128).collect();
    let a = map_indexed_deterministic(&items, ParallelConfig { threads: 1, min_items_for_parallel: 8 }, |_, &i| {
        CreatureBlueprint::from_seed(404, i, 0).to_compact_bytes()
    });
    let b = map_indexed_deterministic(&items, ParallelConfig { threads: 4, min_items_for_parallel: 8 }, |_, &i| {
        CreatureBlueprint::from_seed(404, i, 0).to_compact_bytes()
    });
    assert_eq!(a, b);

    let org = ExpressedOrganism::from_seed_kingdom_plan(1, 2, KingdomId::CrystallineCaverns, BodyPlan::CrystallineConstruct, DevelopmentalStage::MatureAdult);
    let wav = synthesize_creature_voice(&org, VoiceCallKind::HarmonicSong, 0.25);
    assert!(!wav.is_empty());
    assert!(wav.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
}
