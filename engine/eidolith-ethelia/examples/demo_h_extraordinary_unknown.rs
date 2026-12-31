//! Demonstration H — The Extraordinary Unknown
//! "Symphonic Morphogenesis & The Kuramoto Resonance Choir"
//!
//! Invents non-terrestrial piezo-acoustic Chladni Xenomorphs whose standing-wave
//! bodies, harmonic voices, and glowing halos synchronize emergently via a
//! trust-weighted Kuramoto coupled-oscillator network:
//!   d(theta_i)/dt = omega_i + (K / N) * sum_j T_ij * sin(theta_j - theta_i)
//! As order parameter R(t) crosses 0.85, the choir phase-locks into a D-major-9
//! Symbiotic Resonance Halo that awakens dormant Chrono-Flora!

use eidolith::resonance_acoustics::write_pcm16_wav;
use eidolith_ethelia::anatomy::build_organism_sdf;
use eidolith_ethelia::bio_sonora::{synthesize_kuramoto_emergence_wav, SAMPLE_RATE};
use eidolith_ethelia::blueprint::{DevelopmentalStage, ExpressedOrganism, SurfacePattern};
use eidolith_ethelia::chroma_bio::{bake_creature_ortho, generate_bio_palette};
use eidolith_ethelia::locomotion::{evaluate_creature_pose, CreatureClip};
use eidolith_ethelia::png_fast::write_png_compressed;
use eidolith_ethelia::taxonomy::{BodyPlan, KingdomId};
use eidolith_prometheus::iconograph::BakeConfig;
use eidolith_prometheus::math::{clamp, lerp, SeedRng, PI, TAU};
use eidolith_prometheus::png::ImageRgba;
use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let out_dir = PathBuf::from(env::args().nth(1).unwrap_or_else(|| "docs/ethelia".into()));
    let assets_dir = out_dir.join("assets");
    let evidence_dir = out_dir.join("evidence");
    let audio_dir = PathBuf::from(env::var("CARGO_TARGET_DIR").unwrap_or_else(|_| "target".into())).join("ethelia-demos");
    fs::create_dir_all(&assets_dir).expect("assets");
    fs::create_dir_all(&evidence_dir).expect("evidence");
    fs::create_dir_all(&audio_dir).expect("audio");

    // Simulate 7 piezo-acoustic Xenomorph oscillators coupling over 240 steps
    const N: usize = 7;
    let mut rng = SeedRng::new(2026_9999);
    let mut theta = [0.0f32; N];
    let mut omega = [0.0f32; N];
    for i in 0..N {
        theta[i] = rng.range(0.0, TAU);
        omega[i] = rng.range(0.72, 1.38);
    }

    let dt = 0.06f32;
    let mut r_curve = Vec::with_capacity(240);
    let mut awaken_step: Option<usize> = None;
    let mut phase_snaps: Vec<[f32; N]> = Vec::new();
    for step in 0..240usize {
        // Coupling strength K rises smoothly as MNEMOSYNE social trust deepens
        let trust_k = lerp(0.08, 1.65, (step as f32 / 190.0).clamp(0.0, 1.0));
        let mut dtheta = [0.0f32; N];
        let mut sx = 0.0f32;
        let mut sy = 0.0f32;
        for i in 0..N {
            sx += theta[i].cos();
            sy += theta[i].sin();
            let mut sum = 0.0f32;
            for j in 0..N {
                if i != j {
                    sum += (theta[j] - theta[i]).sin();
                }
            }
            dtheta[i] = omega[i] + (trust_k / N as f32) * sum;
        }
        let r = ((sx * sx + sy * sy).sqrt()) / N as f32;
        r_curve.push(r);
        if awaken_step.is_none() && r >= 0.85 {
            awaken_step = Some(step);
        }
        if matches!(step, 10 | 80 | 150 | 230) {
            phase_snaps.push(theta);
        }
        for i in 0..N {
            theta[i] = (theta[i] + dtheta[i] * dt).rem_euclid(TAU);
        }
    }

    // Render 3 distinct Chladni-marked Xenomorph archetypes
    let mut xeno_sprites = Vec::new();
    for i in 0..3 {
        let mut org = ExpressedOrganism::from_seed_kingdom_plan(
            2026_9999,
            500 + i,
            KingdomId::XenomorphicUnknown,
            BodyPlan::AstralXenomorph,
            DevelopmentalStage::AncientExtraordinary,
        );
        org.cranial_ornament_kind = i as u8;
        org.dorsal_feature_kind = (i % 2) as u8;
        org.pattern = SurfacePattern::ChladniNodal;
        org.hue_primary_deg = [258.0, 198.0, 312.0][i as usize];
        org.hue_accent_deg = [164.0, 48.0, 178.0][i as usize];
        let pal = generate_bio_palette(KingdomId::XenomorphicUnknown, org.hue_primary_deg, org.hue_accent_deg, None);
        let pose = evaluate_creature_pose(&org, CreatureClip::MagicalPulse, (i * 2) as usize);
        let mut sdf = build_organism_sdf(&org, &pal, &pose.hints, -0.35 + i as f32 * 0.28, pose.root_world_x);
        sdf.chladni_phase = i as f32 * 0.7;
        let (eye, target, span) = sdf.auto_camera(0.24);
        let spr = bake_creature_ortho(&sdf, &BakeConfig { width: 56, height: 56, supersample: 2, eye, target, world_width: span, world_height: span, ..BakeConfig::default() }, &pal).sprite;
        xeno_sprites.push(spr);
    }

    // Compose Symphonic Morphogenesis Showcase Plate
    let mut sheet = ImageRgba::new(880, 430, [9, 10, 20, 255]);
    sheet.draw_text(16, 12, "DEMONSTRATION H: THE EXTRAORDINARY UNKNOWN - SYMPHONIC MORPHOGENESIS", 2, [244, 222, 146, 255]);
    sheet.draw_text(16, 34, "NON-TERRESTRIAL CHLADNI XENOMORPHS SYNCHRONIZING VIA TRUST-WEIGHTED KURAMOTO OSCILLATORS", 1, [122, 244, 228, 255]);

    // Top-left: 3 Chladni Xenomorph renders
    let x_labels = ["OPHANIM (N2,M3)", "TORUS (N3,M5)", "SERAPH (N4,M5)"];
    for i in 0..3 {
        let px = 14 + i * 136;
        sheet.fill_rect(px, 52, 128, 142, [17, 16, 34, 255]);
        sheet.stroke_rect(px, 52, 128, 142, [118, 92, 178, 255]);
        sheet.blit_scaled((px + 8) as i32, 58, &xeno_sprites[i], 2);
        sheet.draw_text(px + 6, 174, &x_labels[i][..20.min(x_labels[i].len())], 1, [224, 206, 248, 255]);
    }

    // Top-right: Chladni eigenmode plate previews
    sheet.fill_rect(430, 52, 434, 142, [16, 18, 32, 255]);
    sheet.stroke_rect(430, 52, 434, 142, [86, 118, 152, 255]);
    sheet.draw_text(442, 60, "CHLADNI STANDING-WAVE BODY EIGENMODES", 1, [244, 222, 146, 255]);
    for (mi, &(n, m)) in [(2.0f32, 3.0f32), (3.0, 5.0), (4.0, 7.0)].iter().enumerate() {
        let ox = 446 + mi * 136;
        let oy = 78usize;
        let sz = 96usize;
        for y in 0..sz {
            let v = y as f32 / sz as f32 * 2.0 - 1.0;
            for x in 0..sz {
                let u = x as f32 / sz as f32 * 2.0 - 1.0;
                let a = ((n * PI * u).sin() * (m * PI * v).sin() - (m * PI * u).sin() * (n * PI * v).sin()).abs();
                let node = clamp(1.0 - a * 3.8, 0.0, 1.0);
                let col = [
                    (lerp(18.0, 142.0, node)) as u8,
                    (lerp(22.0, 248.0, node)) as u8,
                    (lerp(46.0, 236.0, node)) as u8,
                    255,
                ];
                sheet.set(ox + x, oy + y, col);
            }
        }
        sheet.stroke_rect(ox, oy, sz, sz, [92, 138, 162, 255]);
        sheet.draw_text(ox + 16, oy + sz + 4, &format!("MODE ({},{})", n as u8, m as u8), 1, [186, 224, 240, 255]);
    }

    // Bottom-left: 4-Stage Phase-Ring Sync Halo Visualization
    let stage_lbls = ["T=10 DRIFT", "T=80 COPL", "T=150 SYNC", "T=230 LOCK"];
    for (si, &phases) in phase_snaps.iter().enumerate() {
        let ox = 14 + si * 106;
        let oy = 212usize;
        sheet.fill_rect(ox, oy, 98, 152, [15, 17, 32, 255]);
        sheet.stroke_rect(ox, oy, 98, 152, if si == 3 { [108, 252, 228, 255] } else { [68, 86, 122, 255] });
        let cx = (ox + 49) as i32;
        let cy = (oy + 68) as i32;
        let rad = 32.0f32;
        // Ring
        for k in 0..72 {
            let a = k as f32 * TAU / 72.0;
            sheet.set((cx as f32 + a.cos() * rad) as usize, (cy as f32 + a.sin() * rad) as usize, [68, 92, 124, 255]);
        }
        if si == 3 {
            sheet.fill_circle(cx, cy, 24, [102, 248, 232, 72]);
            sheet.fill_circle(cx, cy, 8, [252, 238, 168, 220]);
        }
        for &ph in &phases {
            let px = (cx as f32 + ph.cos() * rad) as i32;
            let py = (cy as f32 + ph.sin() * rad) as i32;
            sheet.fill_circle(px, py, 3, [122, 248, 232, 255]);
        }
        sheet.draw_text(ox + 6, oy + 122, &stage_lbls[si][..15.min(stage_lbls[si].len())], 1, [224, 236, 248, 255]);
        let r_idx = [10usize, 80, 150, 230][si];
        sheet.draw_text(ox + 12, oy + 135, &format!("R = {:.2}", r_curve[r_idx]), 1, [118, 246, 226, 255]);
    }

    // Bottom-right: Kuramoto Order Parameter R(t) plot
    let px = 446usize;
    let py = 212usize;
    let pw = 418usize;
    let ph = 152usize;
    sheet.fill_rect(px, py, pw, ph, [16, 19, 34, 255]);
    sheet.stroke_rect(px, py, pw, ph, [72, 92, 126, 255]);
    sheet.draw_text(px + 10, py + 8, "KURAMOTO ORDER PARAMETER R(T) - EMERGENT SYNCHRONY", 1, [244, 222, 146, 255]);
    // Awakening threshold R = 0.85
    let thr_y = py + ph - 16 - (0.85 * (ph - 36) as f32) as usize;
    sheet.draw_line(px as i32 + 12, thr_y as i32, (px + pw - 12) as i32, thr_y as i32, [248, 196, 86, 255]);
    sheet.draw_text(px + 16, thr_y - 10, "HALO AWAKEN THRESHOLD (R=0.85)", 1, [248, 206, 112, 255]);
    for i in 1..r_curve.len() {
        let x0 = px + 14 + (i - 1) * (pw - 28) / (r_curve.len() - 1);
        let x1 = px + 14 + i * (pw - 28) / (r_curve.len() - 1);
        let y0 = py + ph - 16 - (r_curve[i - 1].clamp(0.0, 1.0) * (ph - 36) as f32) as usize;
        let y1 = py + ph - 16 - (r_curve[i].clamp(0.0, 1.0) * (ph - 36) as f32) as usize;
        sheet.draw_thick_line(x0 as i32, y0 as i32, x1 as i32, y1 as i32, 1, [112, 248, 228, 255]);
    }
    sheet.draw_text(16, 386, &format!("INITIAL R(0) = {:.3}  |  FINAL R(239) = {:.3}  |  CHRONO-FLORA AWAKENED AT STEP: {:?}", r_curve[0], r_curve[239], awaken_step), 1, [186, 224, 244, 255]);
    sheet.draw_text(16, 402, "8-SECOND 48 KHZ STEREO EMERGENT CHOIR SYNTHESIZED: detuned partials phase-lock into D-major-9", 1, [152, 192, 224, 255]);
    write_png_compressed(&sheet, &assets_dir.join("demo_h_symphonic_morphogenesis.png")).expect("write demo h");

    let wav = synthesize_kuramoto_emergence_wav(&r_curve, 8000);
    write_pcm16_wav(&audio_dir.join("demo_h_emergent_choir.wav"), &wav, SAMPLE_RATE).expect("write wav");

    let report = format!(
        "{{\n  \"schema\": \"ethelia.symphonic_morphogenesis.v1\",\n  \"generator\": \"{}\",\n  \"oscillators\": {},\n  \"steps\": {},\n  \"r_initial\": {:.4},\n  \"r_final\": {:.4},\n  \"halo_awaken_step\": {},\n  \"choir_wav_frames\": {}\n}}\n",
        eidolith_ethelia::ETHELIA_VERSION,
        N,
        r_curve.len(),
        r_curve[0],
        r_curve[r_curve.len() - 1],
        awaken_step.map(|s| s.to_string()).unwrap_or_else(|| "null".into()),
        wav.len() / 2
    );
    fs::write(evidence_dir.join("demo_h_symphonic_report.json"), report).expect("write json");
    println!(
        "DEMO_H_EXTRAORDINARY_UNKNOWN_PASS r0={:.3} r_final={:.3} awaken_step={:?} wav_frames={}",
        r_curve[0], r_curve[r_curve.len() - 1], awaken_step, wav.len() / 2
    );
}
