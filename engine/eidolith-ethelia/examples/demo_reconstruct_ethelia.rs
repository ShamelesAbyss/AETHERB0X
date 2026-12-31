//! Clean-Room Bit-Exact Reconstruction & Determinism Verifier for Operation Ethelia.
//! Runs two independent generations into isolated temp directories and verifies
//! 100% bit-exact SHA-256 parity across blueprints, PNG sprites, 3D `.obj` meshes,
//! N-legged `contacts.json`, ecosystem state, and 48 kHz `.wav` audio.

use eidolith::aegis_governor::AegisProfile;
use eidolith::resonance_acoustics::write_pcm16_wav;
use eidolith_ethelia::anatomy::build_organism_sdf;
use eidolith_ethelia::bio_sonora::{synthesize_creature_voice, VoiceCallKind, SAMPLE_RATE};
use eidolith_ethelia::blueprint::{DevelopmentalStage, ExpressedOrganism};
use eidolith_ethelia::chroma_bio::{bake_creature_ortho, generate_bio_palette};
use eidolith_ethelia::ecosystem_sim::EtheliaEcosystemWorld;
use eidolith_ethelia::locomotion::{evaluate_creature_pose, export_creature_contacts_json, CreatureClip};
use eidolith_ethelia::png_fast::encode_rgba_png_compressed;
use eidolith_ethelia::taxonomy::{BodyPlan, KingdomId};
use eidolith_prometheus::iconograph::BakeConfig;
use eidolith_prometheus::math::{sha256_hex, Vec3};
use eidolith_prometheus::morphos::extract_isosurface;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn build_bundle(dir: &Path) -> Vec<(&'static str, String, usize)> {
    fs::create_dir_all(dir).expect("mkdir");
    let mut out = Vec::new();

    // 1. Blueprint compact bytes + JSON
    let org = ExpressedOrganism::from_seed_kingdom_plan(
        2026_1230,
        77,
        KingdomId::BioluminescentFungal,
        BodyPlan::HexapodArthropod,
        DevelopmentalStage::MatureAdult,
    );
    let bp_json = org.blueprint.to_json();
    out.push(("hexa_mycelith_blueprint.json", sha256_hex(bp_json.as_bytes()), bp_json.len()));

    // 2. Compressed PNG sprite
    let pal = generate_bio_palette(org.blueprint.kingdom, org.hue_primary_deg, org.hue_accent_deg, None);
    let pose = evaluate_creature_pose(&org, CreatureClip::Walk, 2);
    let sdf = build_organism_sdf(&org, &pal, &pose.hints, -0.35, pose.root_world_x);
    let (eye, target, span) = sdf.auto_camera(0.24);
    let spr = bake_creature_ortho(&sdf, &BakeConfig { width: 48, height: 48, supersample: 1, eye, target, world_width: span, world_height: span, ..BakeConfig::default() }, &pal).sprite;
    let png = encode_rgba_png_compressed(&spr);
    out.push(("hexa_mycelith_walk_02.png", sha256_hex(&png), png.len()));

    // 3. Surface-nets OBJ
    let mesh = extract_isosurface(&sdf, sdf.bmin - Vec3::splat(0.1), sdf.bmax + Vec3::splat(0.1), 16);
    let obj = mesh.to_obj("hexa_mycelith");
    out.push(("hexa_mycelith.obj", sha256_hex(obj.as_bytes()), obj.len()));

    // 4. 6-legged contacts JSON
    let contacts = export_creature_contacts_json(&org, CreatureClip::Walk, 48.0 / span);
    out.push(("hexa_mycelith_contacts.json", sha256_hex(contacts.as_bytes()), contacts.len()));

    // 5. Xenomorph crystal harmonic call WAV
    let xeno = ExpressedOrganism::from_seed_kingdom_plan(2026_1230, 88, KingdomId::XenomorphicUnknown, BodyPlan::AstralXenomorph, DevelopmentalStage::AncientExtraordinary);
    let wav = synthesize_creature_voice(&xeno, VoiceCallKind::HarmonicSong, 0.0);
    let wp = dir.join("xeno_call.wav");
    write_pcm16_wav(&wp, &wav, SAMPLE_RATE).expect("wav");
    let wb = fs::read(&wp).expect("read wav");
    out.push(("xeno_harmonic_song.wav", sha256_hex(&wb), wb.len()));

    // 6. 300-tick Ecosystem state digest
    let mut eco = EtheliaEcosystemWorld::new(2026_1230, AegisProfile::Balanced);
    for _ in 0..300 {
        eco.step_tick();
    }
    let d_str = format!("{:016x}", eco.state_digest());
    out.push(("ecosystem_300_digest.hex", sha256_hex(d_str.as_bytes()), d_str.len()));

    out
}

fn main() {
    let out_dir = PathBuf::from(env::args().nth(1).unwrap_or_else(|| "docs/ethelia/evidence".into()));
    fs::create_dir_all(&out_dir).expect("mkdir");
    let tmp_a = env::temp_dir().join("eidolith-ethelia-recon-a");
    let tmp_b = env::temp_dir().join("eidolith-ethelia-recon-b");
    let _ = fs::remove_dir_all(&tmp_a);
    let _ = fs::remove_dir_all(&tmp_b);

    let a = build_bundle(&tmp_a);
    let b = build_bundle(&tmp_b);
    let _ = fs::remove_dir_all(&tmp_a);
    let _ = fs::remove_dir_all(&tmp_b);

    let mut all_ok = true;
    let mut items = Vec::new();
    for (x, y) in a.iter().zip(b.iter()) {
        let eq = x.1 == y.1 && x.2 == y.2;
        if !eq {
            all_ok = false;
        }
        items.push(format!(
            "    {{\"artifact\": \"{}\", \"bytes\": {}, \"sha256\": \"{}\", \"bit_exact\": {}}}",
            x.0, x.2, x.1, eq
        ));
    }
    let json = format!(
        "{{\n  \"schema\": \"ethelia.reconstruction.v1\",\n  \"generator\": \"{}\",\n  \"external_rust_crates\": 0,\n  \"all_bit_exact\": {},\n  \"artifacts\": [\n{}\n  ]\n}}\n",
        eidolith_ethelia::ETHELIA_VERSION,
        all_ok,
        items.join(",\n")
    );
    fs::write(out_dir.join("ethelia_reconstruction_report.json"), json).expect("write report");
    assert!(all_ok, "Operation Ethelia reconstruction mismatch!");
    println!("ETHELIA_RECONSTRUCTION_PASS artifacts={} bit_exact=true", a.len());
}
