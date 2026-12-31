//! Comprehensive quality assurance & computational integrity suite for Operation Ethelia.

use eidolith::aegis_governor::AegisProfile;
use eidolith::hereditas::{recombine_v1, ProbabilityQ16, ReproductionKey, TraitRule};
use eidolith::parallel::{map_indexed_deterministic, ParallelConfig};
use eidolith_ethelia::anatomy::build_organism_sdf;
use eidolith_ethelia::behavior::{CognitiveCompanionSim, PersonalityVector, RelationshipStage};
use eidolith_ethelia::bio_sonora::{synthesize_creature_voice, VoiceCallKind};
use eidolith_ethelia::blueprint::{
    ethelia_genome_schema, AfflictionProfile, CreatureBlueprint, DevelopmentalStage,
    DiscoveryTuning, ExpressedOrganism, RegionalEnvironment,
};
use eidolith_ethelia::chroma_bio::{bake_creature_ortho, evaluate_aesthetics, generate_bio_palette};
use eidolith_ethelia::ecosystem_sim::{EtheliaEcosystemWorld, SimLodLevel};
use eidolith_ethelia::foundry::SharedSpeciesTemplate;
use eidolith_ethelia::locomotion::{
    evaluate_creature_pose, validate_creature_locomotion, CreatureClip,
};
use eidolith_ethelia::png_fast::encode_rgba_png_compressed;
use eidolith_ethelia::taxonomy::{BodyPlan, EtheliaSeedKey, EtheliaStreams, KingdomId, StreamDomain};
use eidolith_prometheus::iconograph::BakeConfig;

#[test]
fn domain_streams_are_isolated() {
    let key = EtheliaSeedKey::for_species(987654321, -4, 7, 13);
    let streams = EtheliaStreams::new(key);
    let mut morph_a = streams.stream(StreamDomain::Morphology);
    let mut beh_a = streams.stream(StreamDomain::BehaviorCortex);
    let vals_m_a: Vec<u64> = (0..8).map(|_| morph_a.next_u64()).collect();
    let vals_b_a: Vec<u64> = (0..8).map(|_| beh_a.next_u64()).collect();

    // Burn arbitrarily many draws from CosmeticDetail & AudioSonora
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
fn hereditas_schema_valid_and_recombine_works() {
    let schema = ethelia_genome_schema();
    schema.validate().expect("32-gene Ethelia schema must validate");
    assert_eq!(schema.genes.len(), 32);

    let a = CreatureBlueprint::from_seed(111, 1, 0);
    let b = CreatureBlueprint::from_seed(111, 2, 0);
    assert!(a.genome.validate(&schema).is_ok());
    assert!(b.genome.validate(&schema).is_ok());

    let ua = a.to_hereditas_u16();
    let ub = b.to_hereditas_u16();
    let rule = TraitRule {
        min: 0,
        max: 1000,
        inherit_a: ProbabilityQ16::HALF,
        mutation: ProbabilityQ16::from_raw(12_000).unwrap(),
        max_delta: 40,
    };
    let child = recombine_v1(&ua, &ub, &[rule; 32], ReproductionKey { world_seed: 111, birth_ordinal: 99 })
        .expect("recombine_v1 must succeed on Ethelia genes");
    assert!(child.values.iter().all(|&v| v <= 1000));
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
        assert_eq!(bp.to_compact_bytes().len(), 102);
        let pose = evaluate_creature_pose(&org, CreatureClip::Walk, (i as usize) % 8);
        assert!(pose.ground_penetration_m <= 0.001, "ground pen at {i}: {}", pose.ground_penetration_m);
        assert!(pose.max_bone_stretch_ratio <= 0.05, "bone stretch at {i}: {}", pose.max_bone_stretch_ratio);
    }
}

#[test]
fn multi_leg_walk_contact_pin_drift_passes() {
    for plan in [
        BodyPlan::MyceloidBiped,
        BodyPlan::TroglodyteHumanoid,
        BodyPlan::CervidQuadruped,
        BodyPlan::ArmoredCarapace,
        BodyPlan::HexapodArthropod,
        BodyPlan::OctopodArachnid,
        BodyPlan::ColossalBehemoth,
    ] {
        let org = ExpressedOrganism::from_seed_kingdom_plan(42, 7, KingdomId::BioluminescentFungal, plan, DevelopmentalStage::MatureAdult);
        let r = validate_creature_locomotion(&org, CreatureClip::Walk, 48.0 / 2.1, 1.5);
        assert!(r.pass, "locomotion failed for {plan:?}: {r:?}");
        assert!(r.max_pin_drift_px < 0.05, "unexpected drift for {plan:?}: {}", r.max_pin_drift_px);
    }
}

#[test]
fn iconograph_glow_on_and_off_quality_all_16_bauplans() {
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
        // Compressed PNG signature & integrity
        let png = encode_rgba_png_compressed(&on);
        assert_eq!(&png[0..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    }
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
fn ecosystem_bounded_2000_ticks_and_lod_conserves_identities() {
    let mut eco = EtheliaEcosystemWorld::new(8888, AegisProfile::Balanced);
    let initial_named: Vec<u64> = eco.active_entities.iter().filter(|e| e.is_named_or_rare).map(|e| e.id).collect();
    let initial_total = eco.total_tracked_individuals();

    for t in 1..=2000 {
        eco.step_tick();
        if t == 500 {
            eco.fold_to_lod(SimLodLevel::Level0Dormant);
            assert_eq!(eco.total_tracked_individuals(), initial_total);
            assert!(eco.active_entities.is_empty());
        }
        if t == 750 {
            eco.unfold_to_lod(SimLodLevel::Level3FullArtistic);
            assert_eq!(eco.total_tracked_individuals(), initial_total);
            let after_named: Vec<u64> = eco.active_entities.iter().filter(|e| e.is_named_or_rare).map(|e| e.id).collect();
            for nid in &initial_named {
                assert!(after_named.contains(nid), "named identity {nid} lost across LOD unfold");
            }
        }
    }
    assert!(eco.flora_biomass >= 8.0 && eco.herbivore_pop >= 5.0 && eco.predator_pop >= 1.5);
    assert!(eco.oracle.total_recorded() > 0);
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
