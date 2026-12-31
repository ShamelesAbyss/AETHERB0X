//! SONORA-Ethelia — Anatomy-coupled procedural creature vocalizations,
//! multi-species harmonic choirs, and Chladni/Kuramoto resonance synthesis.
//!
//! Directly reuses `eidolith::resonance_acoustics` (`ACOUSTIC_SAMPLE_RATE = 48_000`,
//! `AcousticPath`, `AudioBusId`, `BusMixer`) and `eidolith_prometheus::sonora`.

use crate::blueprint::ExpressedOrganism;
use crate::taxonomy::{BodyPlan, KingdomId};
use eidolith::resonance_acoustics::{AcousticPath, AudioBusId, BusMixer, ACOUSTIC_SAMPLE_RATE};
use eidolith_prometheus::chroma::MaterialId;
use eidolith_prometheus::math::{clamp, lerp, SeedRng, PI, TAU};
use eidolith_prometheus::sonora::{stamp_stereo, synthesize_modal_impact};

pub const SAMPLE_RATE: u32 = ACOUSTIC_SAMPLE_RATE;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum VoiceCallKind {
    IdleBreath,
    CuriousChirp,
    CompanionGreeting,
    WarningClick,
    ThreatCall,
    HarmonicSong,
}

/// Synthesize a deterministic stereo 48 kHz voice call uniquely shaped by
/// an organism's `BodyPlan`, `mass_kg`, `voice_pitch_mult`, `KingdomId`, and personality.
pub fn synthesize_creature_voice(
    org: &ExpressedOrganism,
    call: VoiceCallKind,
    pan: f32,
) -> Vec<f32> {
    let sr = SAMPLE_RATE as f32;
    let duration_ms: u32 = match call {
        VoiceCallKind::WarningClick => 180,
        VoiceCallKind::CuriousChirp => 320,
        VoiceCallKind::CompanionGreeting => 460,
        VoiceCallKind::IdleBreath => 440,
        VoiceCallKind::ThreatCall => 580,
        VoiceCallKind::HarmonicSong => 900,
    };
    let frames = ((u64::from(SAMPLE_RATE) * u64::from(duration_ms)) / 1000) as usize;
    let mut rng = SeedRng::new(org.blueprint.audio_seed ^ (call as u64 + 0x501C));

    let base_f0 = match org.blueprint.plan {
        BodyPlan::ColossalBehemoth => 58.0,
        BodyPlan::ArmoredCarapace | BodyPlan::BurrowingVermiform => 108.0,
        BodyPlan::CervidQuadruped | BodyPlan::BotanicalAmbulatory => 176.0,
        BodyPlan::MyceloidBiped | BodyPlan::TroglodyteHumanoid => 285.0,
        BodyPlan::SerpentineSegmented | BodyPlan::AquaticPelagic => 220.0,
        BodyPlan::AerostatMedusa | BodyPlan::GelatinousAmoeboid => 330.0,
        BodyPlan::HexapodArthropod | BodyPlan::OctopodArachnid => 540.0,
        BodyPlan::AvianWinged => 690.0,
        BodyPlan::CrystallineConstruct | BodyPlan::AstralXenomorph => 440.0,
    } * org.voice_pitch_mult;

    let is_crystalline = matches!(
        org.blueprint.kingdom,
        KingdomId::CrystallineCaverns | KingdomId::XenomorphicUnknown
    ) || matches!(
        org.blueprint.plan,
        BodyPlan::CrystallineConstruct | BodyPlan::AstralXenomorph
    );
    let is_insect_click = matches!(
        org.blueprint.plan,
        BodyPlan::HexapodArthropod | BodyPlan::OctopodArachnid
    );

    let angle = (clamp(pan, -1.0, 1.0) * 0.5 + 0.5) * std::f32::consts::FRAC_PI_2;
    let pan_l = angle.cos();
    let pan_r = angle.sin();
    let mut phase = 0.0f32;
    let (mut y1_a, mut y2_a) = (0.0f32, 0.0f32);
    let (mut y1_b, mut y2_b) = (0.0f32, 0.0f32);
    let mut out = Vec::with_capacity(frames * 2);

    for i in 0..frames {
        let u = i as f32 / frames.max(1) as f32;
        let t = i as f32 / sr;
        let (f_mul, f1, f2, breath, env) = match call {
            VoiceCallKind::IdleBreath => (1.0, base_f0 * 1.9, base_f0 * 3.8, 0.72, (u * PI).sin().powf(1.5) * 0.30),
            VoiceCallKind::CuriousChirp => (lerp(0.92, 1.58, u * u), base_f0 * 2.1, base_f0 * 4.2, 0.20, (u * PI).sin().powf(0.8) * 0.55),
            VoiceCallKind::CompanionGreeting => (1.0 + 0.18 * (u * TAU * 2.0).sin(), base_f0 * 2.2, base_f0 * 3.6, 0.14, (u * PI).sin().powf(0.75) * 0.58),
            VoiceCallKind::WarningClick => (lerp(1.4, 0.75, u), base_f0 * 2.6, base_f0 * 5.0, 0.45, (-t / 0.045).exp() * 0.65),
            VoiceCallKind::ThreatCall => (lerp(1.15, 0.62, u), base_f0 * 1.6, base_f0 * 2.9, 0.62, (u * PI).sin().powf(0.55) * 0.70),
            VoiceCallKind::HarmonicSong => (1.0 + 0.06 * (u * TAU * 3.0).sin(), base_f0 * 2.0, base_f0 * 3.0, 0.08, (u * PI).sin().powf(0.7) * 0.52),
        };

        let f0 = clamp(base_f0 * f_mul, 42.0, 2800.0);
        let sample = if is_crystalline {
            // Pure modal harmonic bell partials (Chladni/crystal voice)
            let p1 = (TAU * f0 * t).sin() * 0.55;
            let p2 = (TAU * f0 * 1.502 * t).sin() * 0.32 * (-t / 0.55).exp();
            let p3 = (TAU * f0 * 2.412 * t).sin() * 0.20 * (-t / 0.38).exp();
            (p1 + p2 + p3) * env
        } else if is_insect_click {
            // Rapid stridulation pulse train
            let pulse = ((t * (28.0 + org.playfulness * 24.0) * TAU).sin() > 0.2) as u8 as f32;
            let tone = (TAU * f0 * t).sin() * 0.65 + rng.signed() * 0.35;
            tone * (0.25 + 0.75 * pulse) * env
        } else {
            // Dual-formant resonant vocal tract
            phase += f0 / sr;
            if phase >= 1.0 {
                phase -= phase.floor();
            }
            let src = (2.0 * phase - 1.0) * (1.0 - breath) + rng.signed() * breath;
            let r1 = 0.965f32;
            let c1 = 2.0 * r1 * (TAU * clamp(f1, 120.0, 4800.0) / sr).cos();
            let o1 = (1.0 - r1) * src + c1 * y1_a - r1 * r1 * y2_a;
            y2_a = y1_a;
            y1_a = o1;

            let r2 = 0.950f32;
            let c2 = 2.0 * r2 * (TAU * clamp(f2, 240.0, 6200.0) / sr).cos();
            let o2 = (1.0 - r2) * src + c2 * y1_b - r2 * r2 * y2_b;
            y2_b = y1_b;
            y1_b = o2;

            (o1 * 0.85 + o2 * 0.55) * env * 2.1
        };

        let lim = sample.tanh();
        out.push((lim * pan_l).tanh());
        out.push((lim * pan_r).tanh());
    }
    out
}

/// Synthesize a multi-voice fungal clade choir + mossy footsteps using `BusMixer`.
pub fn synthesize_clade_choir(orgs: &[ExpressedOrganism], duration_ms: u32, seed: u64) -> Vec<f32> {
    let frames = ((u64::from(SAMPLE_RATE) * u64::from(duration_ms)) / 1000) as usize;
    let mut master = vec![0.0f32; frames * 2];
    let mut voice_bus = vec![0.0f32; frames * 2];
    let mut sfx_bus = vec![0.0f32; frames * 2];
    let mixer = BusMixer::default();

    for (i, org) in orgs.iter().enumerate().take(6) {
        let pan = if orgs.len() <= 1 { 0.0 } else { lerp(-0.65, 0.65, i as f32 / (orgs.len() - 1) as f32) };
        let start_ms = (i as u32 * 520 + 250).min(duration_ms.saturating_sub(250));
        let call = if i % 3 == 0 {
            VoiceCallKind::HarmonicSong
        } else if i % 2 == 0 {
            VoiceCallKind::CompanionGreeting
        } else {
            VoiceCallKind::CuriousChirp
        };
        let clip = synthesize_creature_voice(org, call, pan);
        stamp_stereo(&mut voice_bus, &clip, start_ms, 0.62);

        let step_ms = (start_ms + 180).min(duration_ms.saturating_sub(150));
        let step = synthesize_modal_impact(
            MaterialId::Moss,
            0.7,
            AcousticPath { distance: 5.0, occlusion_gain: 0.85, enclosure: 0.68, brightness: 0.62, pan, occluded_tiles: 0 },
            180,
            seed ^ (i as u64 + 31),
        );
        stamp_stereo(&mut sfx_bus, &step, step_ms, 0.45);
    }

    mixer.mix_into(&mut master, AudioBusId::Voice, &voice_bus);
    mixer.mix_into(&mut master, AudioBusId::WorldSfx, &sfx_bus);
    master
}

/// Synthesize an emergent **Kuramoto Resonance Choir** (Demo H): initially drifting,
/// detuned xenomorph voices gradually phase-lock into a shimmering harmonic D-major-9 chord!
pub fn synthesize_kuramoto_emergence_wav(
    order_curve: &[f32],
    duration_ms: u32,
) -> Vec<f32> {
    let sr = SAMPLE_RATE as f32;
    let frames = ((u64::from(SAMPLE_RATE) * u64::from(duration_ms)) / 1000) as usize;
    let chord = [146.83f32, 220.00, 293.66, 369.99, 440.00, 554.37, 659.25];
    let detune = [-18.5f32, 24.0, -31.0, 14.5, -22.0, 29.0, -16.0];
    let mut phases = [0.0f32; 7];
    let mut out = Vec::with_capacity(frames * 2);

    for i in 0..frames {
        let u = i as f32 / frames.max(1) as f32;
        let oi = ((u * (order_curve.len().saturating_sub(1)) as f32).round() as usize)
            .min(order_curve.len().saturating_sub(1));
        let r = if order_curve.is_empty() { u } else { order_curve[oi] };
        let env = (u * PI).sin().powf(0.35) * 0.42;

        let mut l_acc = 0.0f32;
        let mut r_acc = 0.0f32;
        for v in 0..7 {
            let freq = chord[v] + detune[v] * (1.0 - r * r);
            phases[v] += freq / sr;
            if phases[v] >= 1.0 {
                phases[v] -= phases[v].floor();
            }
            let shimmer = 1.0 + 0.08 * r * (i as f32 / sr * TAU * (1.5 + v as f32 * 0.4)).sin();
            let s = ((TAU * phases[v]).sin() + 0.28 * r * (TAU * phases[v] * 2.0).sin()) * shimmer;
            let pan = v as f32 / 6.0;
            l_acc += s * (1.0 - pan * 0.65);
            r_acc += s * (0.35 + pan * 0.65);
        }
        out.push((l_acc * env * 0.45).tanh());
        out.push((r_acc * env * 0.45).tanh());
    }
    out
}
