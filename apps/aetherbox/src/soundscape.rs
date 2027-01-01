//! Procedural source audio. Call on a worker, not in a device callback.
use eidolith::resonance_acoustics::{AcousticPath, AudioBusId, BusMixer};
use eidolith_ethelia::{
    bio_sonora::{synthesize_creature_voice, synthesize_kuramoto_emergence_wav, VoiceCallKind},
    blueprint::{CreatureBlueprint, ExpressedOrganism},
};
use eidolith_prometheus::{
    chroma::MaterialId,
    sonora::{stamp_stereo, synthesize_modal_impact, synthesize_sfx, SfxParams, Waveform},
};

pub use eidolith_ethelia::bio_sonora::SAMPLE_RATE;
pub const MAX_DURATION_MS: u32 = 4_000;
pub const MAX_EVENTS: usize = 24;
const MAX_NODES: usize = 8;
const ORDER_STEPS: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventKind {
    Terrain,
    Water,
    Ignite,
    Eruption,
    Bloom,
    Blight,
    FoundSettlement,
    Trade,
    Conflict,
    SiltSettled,
    SiegeLaunched,
    MagmaOpened,
    FlintBurst,
    CinderBurst,
    Creature { species: u32, individual: u64 },
}

#[derive(Clone, Copy, Debug)]
pub struct SoundEvent {
    /// Milliseconds relative to this output buffer's first sample.
    pub at_ms: u32,
    /// Stable unique ID; duplicate IDs in the window are ignored.
    pub id: u64,
    pub pan: f32,
    pub kind: EventKind,
}

/// One observed organism or settlement. Trust is an unsigned fixed-point
/// measure in 0..=255; phase is in 0..=65535 turns.
#[derive(Clone, Copy, Debug)]
pub struct ChoirObservation {
    pub phase: u16,
    pub trust: u8,
    /// Signed natural drift in hundredths of a radian per second.
    pub drift: i16,
}

pub fn order_curve(observations: &[ChoirObservation]) -> [f32; ORDER_STEPS] {
    let data = &observations[..observations.len().min(MAX_NODES)];
    let mut curve = [0.0; ORDER_STEPS];
    if data.len() < 2 {
        return curve;
    }
    let mut phase = [0.0f32; MAX_NODES];
    let mut weight = [0.0f32; MAX_NODES];
    let mut drift = [0.0f32; MAX_NODES];
    for (i, o) in data.iter().enumerate() {
        phase[i] = f32::from(o.phase) * std::f32::consts::TAU / 65536.0;
        weight[i] = f32::from(o.trust) / 255.0;
        drift[i] = (f32::from(o.drift) * 0.01).clamp(-4.0, 4.0);
    }
    let n = data.len();
    for item in &mut curve {
        let mut x = 0.0;
        let mut y = 0.0;
        let mut next = phase;
        for i in 0..n {
            x += phase[i].cos();
            y += phase[i].sin();
            let mut coupling = 0.0;
            for j in 0..n {
                // Symmetric trust gates coupling, not the count of observations.
                coupling += weight[i].min(weight[j]) * (phase[j] - phase[i]).sin();
            }
            next[i] += 0.045 * (drift[i] + 4.2 * coupling / n as f32);
        }
        phase = next;
        *item = (x.hypot(y) / n as f32).clamp(0.0, 1.0);
    }
    curve
}

fn path(pan: f32) -> AcousticPath {
    AcousticPath {
        distance: 3.0,
        occlusion_gain: 0.92,
        enclosure: 0.22,
        brightness: 0.78,
        pan,
        occluded_tiles: 0,
    }
}

fn play(seed: u64, e: SoundEvent, pan: f32) -> (AudioBusId, Vec<f32>) {
    if let EventKind::Creature {
        species,
        individual,
    } = e.kind
    {
        let org = ExpressedOrganism::from_blueprint(CreatureBlueprint::from_seed(
            seed, species, individual,
        ));
        return (
            AudioBusId::Voice,
            synthesize_creature_voice(&org, VoiceCallKind::CuriousChirp, pan),
        );
    }
    if e.kind == EventKind::SiltSettled {
        // A short wet arrival followed by a soft earthy settle, not a rain
        // splash. Both layers are original SONORA material resonances.
        let base = seed ^ e.id;
        let mut wet = path(pan);
        wet.brightness = 0.37;
        let mut soil = wet;
        soil.brightness = 0.24;
        let mut clip = synthesize_modal_impact(MaterialId::Water, 0.64, wet, 158, base);
        let tail = synthesize_modal_impact(
            MaterialId::Moss,
            0.85,
            soil,
            100,
            base ^ 0x5349_4c54_5346_5831,
        );
        stamp_stereo(&mut clip, &tail, 27, 0.64);
        return (AudioBusId::WorldSfx, clip);
    }
    if e.kind == EventKind::SiegeLaunched {
        // A low timber knock, then a short splash as the vessel pushes off.
        // Both layers are original procedural SONORA material resonances.
        let base = seed ^ e.id;
        let mut hull = path(pan);
        hull.brightness = 0.39;
        let mut wake = path(pan);
        wake.brightness = 0.30;
        let mut clip = synthesize_modal_impact(MaterialId::Wood, 1.14, hull, 262, base);
        let splash = synthesize_modal_impact(
            MaterialId::Water,
            0.70,
            wake,
            194,
            base ^ 0x5349_4547_4557_414b,
        );
        stamp_stereo(&mut clip, &splash, 62, 0.60);
        return (AudioBusId::WorldSfx, clip);
    }
    if matches!(e.kind, EventKind::FlintBurst | EventKind::CinderBurst) {
        let base = seed ^ e.id;
        let mut body = path(pan);
        let mut accent = body;
        let (material, tail_material, force, tail_force, ms, tail_ms, offset, domain) =
            if e.kind == EventKind::FlintBurst {
                // A bright chipped-stone snap with a short dry rattle.
                body.brightness = 0.78;
                accent.brightness = 0.56;
                (MaterialId::AncientStone, MaterialId::Bark, 1.04, 0.58,
                 132, 77, 22, 0x464c_494e_545f_5331)
            } else {
                // A low volcanic shove followed by a softer fabric-like rush.
                body.brightness = 0.34;
                accent.brightness = 0.22;
                (MaterialId::Volcanic, MaterialId::Fabric, 0.93, 0.76,
                 256, 170, 41, 0x4349_4e44_4552_5331)
            };
        let mut clip = synthesize_modal_impact(material, force, body, ms, base ^ domain);
        let tail = synthesize_modal_impact(
            tail_material, tail_force, accent, tail_ms, base ^ domain.rotate_left(19),
        );
        stamp_stereo(&mut clip, &tail, offset, 0.52);
        return (AudioBusId::WorldSfx, clip);
    }
    if e.kind == EventKind::MagmaOpened {
        // Low molten pressure followed by two dry rock cracks. No stock
        // clip and no score: the layers are original SONORA resonances.
        let base = seed ^ e.id;
        let mut magma = path(pan);
        magma.brightness = 0.25;
        let mut stone = path(pan);
        stone.brightness = 0.74;
        let mut clip = synthesize_modal_impact(MaterialId::Volcanic, 0.89, magma, 335, base);
        let first = synthesize_modal_impact(
            MaterialId::AncientStone,
            0.52,
            stone,
            109,
            base ^ 0x4d41_474d_415f_3031,
        );
        let second = synthesize_modal_impact(
            MaterialId::AncientStone,
            0.32,
            stone,
            71,
            base ^ 0x4d41_474d_415f_3032,
        );
        stamp_stereo(&mut clip, &first, 36, 0.54);
        stamp_stereo(&mut clip, &second, 123, 0.40);
        return (AudioBusId::WorldSfx, clip);
    }
    let material = match e.kind {
        EventKind::Terrain => Some((MaterialId::AncientStone, 0.9, 130)),
        EventKind::Water => Some((MaterialId::Water, 1.05, 245)),
        EventKind::Eruption => Some((MaterialId::Volcanic, 1.7, 380)),
        EventKind::Trade => Some((MaterialId::Wood, 0.82, 120)),
        EventKind::Conflict => Some((MaterialId::EnchantedMetal, 1.35, 210)),
        _ => None,
    };
    if let Some((mat, velocity, ms)) = material {
        return (
            AudioBusId::WorldSfx,
            synthesize_modal_impact(mat, velocity, path(pan), ms, seed ^ e.id),
        );
    }
    let (wave, f, slide, decay, lpf, gain, ms) = match e.kind {
        EventKind::Ignite => (Waveform::Noise, 520.0, -250.0, 0.10, 0.27, 0.47, 150),
        EventKind::Bloom => (Waveform::Sine, 291.0, 660.0, 0.13, 0.58, 0.32, 185),
        EventKind::Blight => (Waveform::Triangle, 172.0, -190.0, 0.19, 0.24, 0.35, 230),
        EventKind::FoundSettlement => (Waveform::Triangle, 386.0, 240.0, 0.25, 0.72, 0.34, 310),
        _ => unreachable!("material and creature were handled"),
    };
    let mut stereo = synthesize_sfx(
        SfxParams {
            wave,
            start_freq_hz: f,
            freq_slide_hz_s: slide,
            vibrato_hz: 6.0,
            vibrato_depth: 0.03,
            attack_s: 0.004,
            decay_s: decay,
            lp_cutoff: lpf,
            gain,
            seed: seed ^ e.id,
        },
        ms,
    );
    let (l, r) = eidolith::resonance::spatial_gains(pan, 0.0, 4.0);
    for lr in stereo.chunks_exact_mut(2) {
        lr[0] *= l;
        lr[1] *= r;
    }
    (AudioBusId::WorldSfx, stereo)
}

/// Deterministically synthesize bounded interleaved 48kHz stereo, with a
/// muted/idle world represented by an all-zero result. Device output is
/// deliberately the responsibility of the host.
pub fn synthesize(
    seed: u64,
    events: &[SoundEvent],
    observations: &[ChoirObservation],
    duration_ms: u32,
) -> Vec<f32> {
    let ms = duration_ms.min(MAX_DURATION_MS);
    if ms == 0 {
        return Vec::new();
    }
    let len = ms as usize * (SAMPLE_RATE as usize / 1000) * 2;
    let mut out = vec![0.0; len];
    let mut voice = vec![0.0; len];
    let mut sfx = vec![0.0; len];
    let mut seen = [0u64; MAX_EVENTS];
    let mut n = 0;
    for &event in events.iter().take(MAX_EVENTS) {
        if event.at_ms >= ms || seen[..n].contains(&event.id) {
            continue;
        }
        seen[n] = event.id;
        n += 1;
        let pan = if event.pan.is_finite() {
            event.pan.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let (bus, mut clip) = play(seed, event, pan);
        // Ramp voice/tap clip edges on the worker as well as master start;
        // this includes hard maximum windows and clips truncated by a window.
        let available = len - event.at_ms as usize * (SAMPLE_RATE as usize / 1000) * 2;
        clip.truncate(available);
        soften_edges(&mut clip);
        let stem = if bus == AudioBusId::Voice {
            &mut voice
        } else {
            &mut sfx
        };
        stamp_stereo(stem, &clip, event.at_ms, 0.63);
    }
    let mixer = BusMixer::default();
    if observations.len() >= 2 && observations.iter().take(MAX_NODES).any(|o| o.trust > 0) {
        let mut choir = synthesize_kuramoto_emergence_wav(&order_curve(observations), ms);
        for s in &mut choir {
            *s *= 0.23;
        }
        mixer.mix_into(&mut out, AudioBusId::Ambience, &choir);
    }
    mixer.mix_into(&mut out, AudioBusId::WorldSfx, &sfx);
    mixer.mix_into(&mut out, AudioBusId::Voice, &voice);
    soften_edges(&mut out);
    for sample in &mut out {
        *sample = if sample.is_finite() {
            *sample * 0.84
        } else {
            0.0
        };
    }
    out
}

fn soften_edges(stereo: &mut [f32]) {
    let n = stereo.len() / 2;
    for (i, pair) in stereo.chunks_exact_mut(2).enumerate() {
        let gain = (i.min(n - 1 - i) as f32 / 72.0).min(1.0);
        pair[0] *= gain;
        pair[1] *= gain;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(kind: EventKind) -> SoundEvent {
        SoundEvent {
            at_ms: 12,
            id: 19,
            pan: 0.72,
            kind,
        }
    }
    fn observations(trust: u8) -> [ChoirObservation; 4] {
        [
            ChoirObservation {
                phase: 2900,
                trust,
                drift: 17,
            },
            ChoirObservation {
                phase: 10500,
                trust,
                drift: -12,
            },
            ChoirObservation {
                phase: 27000,
                trust,
                drift: 20,
            },
            ChoirObservation {
                phase: 50200,
                trust,
                drift: -8,
            },
        ]
    }
    #[test]
    fn trust_changes_order_and_result() {
        let uncoupled = order_curve(&observations(0));
        let coupled = order_curve(&observations(255));
        assert!(coupled[47] > uncoupled[47] + 0.1);
        assert_ne!(
            synthesize(3, &[], &observations(72), 75),
            synthesize(3, &[], &observations(255), 75)
        );
    }
    #[test]
    fn families_produce_distinct_repeatable_audible_bounded_clips() {
        use EventKind::*;
        let kinds = [
            Terrain,
            Water,
            Ignite,
            Eruption,
            Bloom,
            Blight,
            FoundSettlement,
            Trade,
            Conflict,
            SiegeLaunched,
            MagmaOpened,
            Creature {
                species: 3,
                individual: 12,
            },
        ];
        let mut clips = Vec::new();
        for kind in kinds {
            let e = event(kind);
            let a = synthesize(123, &[e], &[], 100);
            assert_eq!(a, synthesize(123, &[e, e], &[], 100));
            assert_eq!(a.len(), 9600);
            assert!(a.iter().any(|v| v.abs() > 0.002), "{kind:?} inaudible");
            assert!(a.iter().all(|v| v.is_finite() && v.abs() < 0.85));
            assert!(a.chunks_exact(2).any(|lr| lr[0] != lr[1]));
            assert!(clips.iter().all(|previous| *previous != a));
            clips.push(a);
        }
    }
    #[test]
    fn zero_invalid_and_overload_inputs_are_bounded() {
        let e = SoundEvent {
            at_ms: 0,
            id: 1,
            pan: f32::NAN,
            kind: EventKind::Eruption,
        };
        assert!(synthesize(0, &[e], &[], 0).is_empty());
        let many: Vec<_> = (0..200).map(|id| SoundEvent { id, ..e }).collect();
        let a = synthesize(0, &many, &observations(255), 100);
        assert_eq!(
            a,
            synthesize(0, &many[..MAX_EVENTS], &observations(255), 100)
        );
        assert!(a.iter().all(|v| v.is_finite() && v.abs() < 0.85));
        assert_eq!(a[0], 0.0);
        assert_eq!(a[a.len() - 1], 0.0);
        assert_eq!(
            synthesize(0, &[], &[], u32::MAX).len(),
            MAX_DURATION_MS as usize * 96
        );
    }
}
