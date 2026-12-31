//! Bounded original procedural ambience. The worker owns this stream;
//! renderer and audio callbacks consume PCM, not authority or mutable state.
use crate::{
    civilizations::{Accord, Relation},
    soundscape::{order_curve, ChoirObservation, SAMPLE_RATE},
    World,
};
use eidolith::worldforge::cosmogenesis::descriptor::mix64;
use eidolith_prometheus::sonora::{synthesize_sfx, SfxParams, Waveform};

pub const MAX_FRAMES: usize = 4096;
const NODES: usize = 8;
const TOWNS: usize = 4;
const TABLE: usize = 2048;
const DOMAIN: u64 = 0x414d_4249_454e_4345;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Node {
    phase: u16,
    trust: u8,
    drift: i16,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AmbienceObservation {
    nodes: [Node; NODES],
    count: usize,
    pub towns: u8,
    pub fauna: u8,
    pub alliances: u8,
    pub wars: u8,
}

impl AmbienceObservation {
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    fn add(&mut self, seed: u64, actor: u64, trust: u8, drift: i16) {
        if self.count < NODES {
            self.nodes[self.count] = Node {
                phase: (mix64(seed ^ DOMAIN ^ mix64(actor)) >> 48) as u16,
                trust,
                drift,
            };
            self.count += 1;
        }
    }
}

/// Observe a bounded, deterministic subset by stable World storage order.
/// Empty/dead towns and dead creatures do not become voices. Pair facts
/// describe only the included towns; omitted nodes do not change authority.
pub fn observe(w: &World) -> AmbienceObservation {
    let mut out = AmbienceObservation::default();
    let civ = w.civilizations();
    let mut towns = [None; TOWNS];
    for (i, town) in civ
        .towns()
        .iter()
        .filter(|t| t.residents > 0)
        .take(TOWNS)
        .enumerate()
    {
        towns[i] = Some(town);
        out.towns += 1;
    }
    let included = &towns[..usize::from(out.towns)];
    for (i, a) in included.iter().flatten().enumerate() {
        let mut trust = 100_i16 + i16::from(a.residents.min(16)) * 3;
        for (j, b) in included.iter().flatten().enumerate() {
            if i == j {
                continue;
            }
            match civ.relation(a.id, b.id) {
                Some(Relation::War) => {
                    trust -= 80;
                    if i < j {
                        out.wars += 1;
                    }
                }
                Some(Relation::Trade) => trust += 14,
                _ => {}
            }
            match civ.accord(a.id, b.id) {
                Some(Accord::Alliance) => {
                    trust += 95;
                    if i < j {
                        out.alliances += 1;
                    }
                }
                Some(Accord::Truce { .. }) => trust += 24,
                _ => {}
            }
        }
        trust -= (a.hungry_ticks.min(48) / 2) as i16;
        out.add(
            w.seed(),
            u64::from(a.id) ^ (1 << 63),
            trust.clamp(0, 255) as u8,
            i16::from(a.culture as u8) * 16 - 29,
        );
    }
    for c in w
        .bestiary()
        .individuals()
        .filter(|c| c.health > 0)
        .take(NODES - out.count)
    {
        out.fauna += 1;
        out.add(
            w.seed(),
            c.id,
            36 + c.health.min(100),
            i16::from(c.kind as u8) * 19 - 42,
        );
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmbienceError {
    BufferLimit,
}
impl std::fmt::Display for AmbienceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "living ambience: {self:?}")
    }
}
impl std::error::Error for AmbienceError {}

#[derive(Clone, Copy, Default)]
struct Controls {
    level: f32,
    order: f32,
    grit: f32,
    fauna: f32,
}
impl Controls {
    fn from_observation(obs: &AmbienceObservation) -> Self {
        let mut input = [ChoirObservation {
            phase: 0,
            trust: 0,
            drift: 0,
        }; NODES];
        for (dst, n) in input.iter_mut().zip(&obs.nodes) {
            *dst = ChoirObservation {
                phase: n.phase,
                trust: n.trust,
                drift: n.drift,
            };
        }
        let order = order_curve(&input[..obs.count]);
        let tail = &order[32..48];
        Self {
            level: (0.08 + f32::from(obs.towns) * 0.025 + f32::from(obs.fauna) * 0.012).min(0.25),
            order: tail.iter().sum::<f32>() / tail.len() as f32,
            grit: (f32::from(obs.wars) * 0.21).min(1.0),
            fauna: (f32::from(obs.fauna) * 0.17).min(1.0),
        }
    }
    fn glide(&mut self, target: Self) {
        // One-pole continuous approach, consistent regardless of block cuts.
        self.level += (target.level - self.level) * 0.00034;
        self.order += (target.order - self.order) * 0.00018;
        self.grit += (target.grit - self.grit) * 0.00020;
        self.fauna += (target.fauna - self.fauna) * 0.00019;
    }
}

pub struct LivingAmbience {
    seed: u64,
    observation: Option<AmbienceObservation>,
    control: Controls,
    target: Controls,
    phase: [f32; 4],
    sine_table: [f32; TABLE],
    texture: [f32; TABLE],
}

impl LivingAmbience {
    pub fn new(seed: u64) -> Self {
        let sine_table =
            std::array::from_fn(|i| (std::f32::consts::TAU * i as f32 / TABLE as f32).sin());
        // Treat a tiny piece of seeded SONORA noise as a timbre, not a clip
        // fired on every block. Loop edges are windowed and sampled smoothly.
        let sonora = synthesize_sfx(
            SfxParams {
                wave: Waveform::Noise,
                start_freq_hz: 1_720.0,
                freq_slide_hz_s: 0.0,
                vibrato_hz: 0.0,
                vibrato_depth: 0.0,
                attack_s: 0.006,
                decay_s: 0.3,
                lp_cutoff: 0.08,
                gain: 0.50,
                seed: mix64(seed ^ DOMAIN),
            },
            43,
        );
        let texture = std::array::from_fn(|i| {
            let fade = (i.min(TABLE - 1 - i) as f32 / 96.0).min(1.0);
            sonora[i * 2] * fade
        });
        let mut state = Self {
            seed,
            observation: None,
            control: Controls::default(),
            target: Controls::default(),
            phase: [0.0; 4],
            sine_table,
            texture,
        };
        state.reset();
        state
    }

    /// Use on intentional world/session reset, not between adjacent PCM blocks.
    pub fn reset(&mut self) {
        self.observation = None;
        self.control = Controls::default();
        self.target = Controls::default();
        self.phase =
            std::array::from_fn(|i| (mix64(self.seed ^ DOMAIN ^ i as u64) >> 48) as f32 / 65_536.0);
    }

    /// Generate an interleaved 48 kHz stereo block, with a strict frame cap.
    /// Silence on empty/mute is immediate and unambiguous; resuming fades in
    /// from zero. Between active blocks all oscillator phases are retained.
    pub fn render(
        &mut self,
        observed: &AmbienceObservation,
        frames: usize,
        enabled: bool,
    ) -> Result<Vec<f32>, AmbienceError> {
        if frames > MAX_FRAMES {
            return Err(AmbienceError::BufferLimit);
        }
        if frames == 0 {
            return Ok(Vec::new());
        }
        if !enabled || observed.is_empty() {
            self.control.level = 0.0;
            return Ok(vec![0.0; frames * 2]);
        }
        if self.observation.as_ref() != Some(observed) {
            self.target = Controls::from_observation(observed);
            self.observation = Some(observed.clone());
        }
        let mut out = Vec::with_capacity(frames * 2);
        let sr = SAMPLE_RATE as f32;
        let root = 55.0 + (mix64(self.seed ^ DOMAIN) & 31) as f32 * 0.47;
        for _ in 0..frames {
            self.control.glide(self.target);
            let s = self.control;
            let bass = lookup(&self.sine_table, self.phase[0]);
            let high = lookup(&self.sine_table, self.phase[1]);
            let slow = lookup(&self.sine_table, self.phase[2]);
            let grain = lookup(&self.texture, self.phase[3]);
            self.phase[0] = next(self.phase[0], (root + slow * 0.18) / sr);
            self.phase[1] = next(
                self.phase[1],
                (root * (2.19 - s.order * 0.16) + s.grit * 8.0) / sr,
            );
            self.phase[2] = next(self.phase[2], (0.47 + s.fauna * 0.48 + s.grit * 0.52) / sr);
            self.phase[3] = next(self.phase[3], (0.71 + s.grit * 0.52 + s.fauna * 0.11) / sr);
            let breathing = 0.83 + 0.17 * slow;
            let body =
                (bass * (0.44 + s.order * 0.16) + high * (0.10 + s.order * 0.13)) * breathing;
            let air = grain * (0.15 + s.grit * 0.35 + s.fauna * 0.20);
            let stereo = (high * 0.085 + grain * 0.11) * slow;
            out.push(((body + air + stereo) * s.level).clamp(-1.0, 1.0));
            out.push(((body + air - stereo) * s.level).clamp(-1.0, 1.0));
        }
        Ok(out)
    }
}

fn lookup(wave: &[f32; TABLE], phase: f32) -> f32 {
    let p = phase * TABLE as f32;
    let i = p as usize;
    let frac = p - i as f32;
    let a = wave[i & (TABLE - 1)];
    a + (wave[(i + 1) & (TABLE - 1)] - a) * frac
}
fn next(phase: f32, increment: f32) -> f32 {
    let x = phase + increment;
    if x >= 1.0 {
        x - 1.0
    } else {
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bestiary::Kind,
        civilizations::{Culture, Decree},
        Preset,
    };

    const SEED: u64 = 9181;

    fn civic_world() -> World {
        let mut w = World::new(SEED, Preset::Continents, 32).unwrap();
        let (x, y) = (1..31)
            .flat_map(|y| (1..25).map(move |x| (x, y)))
            .find(|&(x, y)| {
                [(x, y), (x + 1, y), (x + 6, y)].into_iter().all(|(x, y)| {
                    w.cell(x, y).is_some_and(|c| {
                        Kind::AetherDrift.suitable(c) && c.water_mu <= 32 && c.temp_d10 <= 420
                    })
                })
            })
            .unwrap();
        assert!(w.found(Culture::Dawnfolk, x, y).is_some());
        assert!(w.found(Culture::Verdant, x + 6, y).is_some());
        w.spawn(Kind::AetherDrift, x + 1, y).unwrap();
        w
    }

    #[test]
    fn stream_is_partition_invariant_bounded_and_finite() {
        assert_eq!(SAMPLE_RATE, 48_000);
        let observed = observe(&civic_world());
        let (mut a, mut b) = (LivingAmbience::new(SEED), LivingAmbience::new(SEED));
        let one = a.render(&observed, 4096, true).unwrap();
        let first = b.render(&observed, 1305, true).unwrap();
        let second = b.render(&observed, 2791, true).unwrap();
        assert_eq!(one, [first, second].concat());
        assert!(one.iter().all(|x| x.is_finite() && x.abs() < 0.24));
        assert!(one.iter().any(|x| x.abs() > 0.02));
        assert!(one.chunks_exact(2).any(|x| (x[1] - x[0]).abs() > 0.001));
        assert_eq!(
            a.render(&observed, MAX_FRAMES + 1, true),
            Err(AmbienceError::BufferLimit)
        );
        assert_eq!(a.render(&observed, 0, true).unwrap().len(), 0);
        a.reset();
        assert_eq!(a.render(&observed, 4096, true).unwrap(), one);
    }

    #[test]
    fn native_alliance_and_ecology_are_observed_without_taking_events_or_mutating_state() {
        let mut w = civic_world();
        let prior = w.canonical_bytes().unwrap();
        let baseline = observe(&w);
        assert_eq!(
            (
                baseline.towns,
                baseline.fauna,
                baseline.alliances,
                baseline.wars
            ),
            (2, 1, 0, 0)
        );
        assert_eq!(w.canonical_bytes().unwrap(), prior);
        assert!(!w.take_sound_events().is_empty());
        w.decree(1, 2, Decree::Alliance).unwrap();
        let allied = observe(&w);
        assert_eq!(allied.alliances, 1);
        assert!(allied.nodes[0].trust > baseline.nodes[0].trust);
        assert!(allied.nodes[1].trust > baseline.nodes[1].trust);
        let (mut a, mut b) = (LivingAmbience::new(SEED), LivingAmbience::new(SEED));
        let warm = a.render(&baseline, 4096, true).unwrap();
        assert_eq!(warm, b.render(&baseline, 4096, true).unwrap());
        let same = a.render(&baseline, 4096, true).unwrap();
        let changed = b.render(&allied, 4096, true).unwrap();
        assert_ne!(same, changed);
        assert!((changed[0] - warm[warm.len() - 2]).abs() < 0.012);
        assert!((changed[1] - warm[warm.len() - 1]).abs() < 0.012);
    }

    #[test]
    fn muted_and_empty_never_emit_audio_and_resume_fades_from_zero() {
        let blank = observe(&World::new(SEED, Preset::Continents, 32).unwrap());
        let lived = observe(&civic_world());
        assert!(blank.is_empty());
        let mut a = LivingAmbience::new(SEED);
        for (snapshot, enabled) in [
            (&blank, true),
            (&lived, false),
            (&lived, true),
            (&blank, true),
            (&lived, false),
        ] {
            let pcm = a.render(snapshot, 4096, enabled).unwrap();
            if snapshot.is_empty() || !enabled {
                assert_eq!(pcm, vec![0.0; 8192]);
            } else {
                assert!(pcm.iter().any(|x| x.abs() > 0.02));
                assert!(pcm[0].abs() < 0.001 && pcm[1].abs() < 0.001);
            }
        }
    }
}
