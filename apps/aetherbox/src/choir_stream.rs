//! Original procedural score with no songs, recordings, or stock samples.
use crate::{
    civilizations::{Accord, Relation},
    skyfronts::FrontKind,
    soundscape::{order_curve, ChoirObservation},
    World,
};
use eidolith::worldforge::cosmogenesis::descriptor::mix64;
pub use eidolith_ethelia::bio_sonora::SAMPLE_RATE;
use eidolith_ethelia::{
    bio_sonora::{synthesize_creature_voice, VoiceCallKind},
    blueprint::{CreatureBlueprint, ExpressedOrganism},
};

const DOMAIN: u64 = 0x4353_5452_4541_4d31;
const N: usize = 8;
const VOICES: usize = 5;
const TABLE: usize = 512;
pub const MAX_FRAMES: usize = 4096;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Node {
    phase: u16,
    trust: u8,
    drift: i16,
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ChoirFrame {
    nodes: [Node; N],
    count: usize,
    cold: i16,
    fog: u16,
    wet: u8,
    snow: u8,
    war: u8,
    fauna_load: u8,
}

impl ChoirFrame {
    fn push(&mut self, seed: u64, key: u64, trust: u8, drift: i16) {
        self.nodes[self.count] = Node {
            phase: (mix64(seed ^ DOMAIN ^ mix64(key)) >> 48) as u16,
            trust,
            drift,
        };
        self.count += 1;
    }
}

pub fn observe(w: &World) -> ChoirFrame {
    let climate = w.age().weather();
    let mut frame = ChoirFrame {
        cold: climate.temp_bias_d10,
        fog: climate.fog_permille,
        ..Default::default()
    };
    // The exclusive mass ecology is not the eight-node Bestiary. Each
    // publication reads its true current living count, no scans, history,
    // playback feedback or newly generated entities.
    if let Some(pop) = w.population() {
        let cells = u32::from(w.side()).pow(2).max(1);
        // At one living organism per two tiles the color is fully present.
        let live = pop.len().min(cells as usize) as u32;
        frame.fauna_load = ((live * 510) / cells).min(255) as u8;
    }
    let civ = w.civilizations();
    for town in civ.towns().iter().filter(|t| t.residents > 0).take(4) {
        let mut trust = 98 + i16::from(town.residents.min(16)) * 3;
        for other in civ
            .towns()
            .iter()
            .filter(|t| t.residents > 0)
            .take(4)
            .filter(|t| t.id != town.id)
        {
            if civ.relation(town.id, other.id) == Some(Relation::War) {
                trust -= 62;
                if town.id < other.id {
                    frame.war += 1;
                }
            }
            if civ.accord(town.id, other.id) == Some(Accord::Alliance) {
                trust += 74;
            }
        }
        frame.push(
            w.seed(),
            u64::from(town.id) ^ (1 << 63),
            trust.clamp(0, 255) as u8,
            town.culture as i16 * 21 - 40,
        );
    }
    for c in w
        .bestiary()
        .individuals()
        .filter(|c| c.health > 0)
        .take(N - frame.count)
    {
        frame.push(
            w.seed(),
            c.id,
            52 + c.health.min(100),
            c.kind as i16 * 18 - 37,
        );
    }
    if let Some(sky) = w.skyfronts() {
        for front in sky.fronts() {
            match front.kind {
                FrontKind::Rain => frame.wet += 1,
                FrontKind::Snow => frame.snow += 1,
            }
        }
    }
    frame
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChoirError {
    InvalidStereoBuffer,
}
impl std::fmt::Display for ChoirError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "choir stream: {self:?}")
    }
}
impl std::error::Error for ChoirError {}

#[derive(Clone, Copy, Default)]
struct Controls {
    level: f32,
    lock: f32,
    cold: f32,
    wet: f32,
    tension: f32,
    fauna: f32,
}
impl Controls {
    fn from_frame(f: ChoirFrame) -> Self {
        let nodes: [ChoirObservation; N] = std::array::from_fn(|i| {
            let n = f.nodes[i];
            ChoirObservation {
                phase: n.phase,
                trust: n.trust,
                drift: n.drift,
            }
        });
        let order = order_curve(&nodes[..f.count]);
        let lock = order[32..].iter().sum::<f32>() / 16.0;
        Self {
            level: 0.10 + f.count as f32 * 0.008,
            lock,
            cold: (f32::from(-f.cold) / 100.0 + f32::from(f.snow) * 0.24).clamp(-1.0, 1.0),
            wet: (f32::from(f.fog) * 0.0007 + f32::from(f.wet) * 0.22).min(1.0),
            tension: (f32::from(f.war) * 0.22).min(1.0),
            fauna: f32::from(f.fauna_load) / 255.0,
        }
    }
    fn step(&mut self, t: Self) {
        self.level += (t.level - self.level) * 0.00012;
        self.lock += (t.lock - self.lock) * 0.00010;
        self.cold += (t.cold - self.cold) * 0.000075;
        self.wet += (t.wet - self.wet) * 0.000083;
        self.tension += (t.tension - self.tension) * 0.000090;
        self.fauna += (t.fauna - self.fauna) * 0.000065;
    }
}

pub struct ChoirStream {
    seed: u64,
    last: Option<ChoirFrame>,
    current: Controls,
    target: Controls,
    phase: [f32; VOICES],
    wave: [f32; TABLE],
    formant: [f32; TABLE],
    breath: f32,
    root: f32,
}

impl ChoirStream {
    pub fn new(seed: u64) -> Self {
        let wave = std::array::from_fn(|i| (std::f32::consts::TAU * i as f32 / TABLE as f32).sin());
        // Actual Ethelia synthesis derived from a domain-isolated fictional
        // creature. Extract a small smooth periodic color table; no voice
        // restarts or buffers are produced by the streaming render path.
        let org = ExpressedOrganism::from_blueprint(CreatureBlueprint::from_seed(
            mix64(seed ^ DOMAIN),
            2,
            1,
        ));
        let voice = synthesize_creature_voice(&org, VoiceCallKind::IdleBreath, 0.0);
        let formant = std::array::from_fn(|i| {
            let s = voice
                .get((2200 + i) * 2)
                .copied()
                .filter(|x| x.is_finite())
                .unwrap_or(0.0);
            s * i.min(TABLE - 1 - i).min(48) as f32 / 48.0
        });
        let mut result = Self {
            seed,
            last: None,
            current: Controls::default(),
            target: Controls::default(),
            phase: [0.0; VOICES],
            wave,
            formant,
            breath: 0.0,
            root: 46.0 + (mix64(seed ^ DOMAIN) >> 59) as f32 * 0.45,
        };
        result.reset();
        result
    }

    pub fn reset(&mut self) {
        self.last = None;
        self.current = Controls::default();
        self.target = Controls::default();
        self.phase =
            std::array::from_fn(|i| (mix64(self.seed ^ DOMAIN ^ i as u64) >> 48) as f32 / 65_536.0);
        self.breath = 0.0;
    }

    /// Caller-owned 48kHz L/R. No allocations/lock on the hot path. Mute
    /// zeroes immediately and pauses phase; on resume the score fades in.
    pub fn render(
        &mut self,
        frame: &ChoirFrame,
        out: &mut [f32],
        enabled: bool,
    ) -> Result<(), ChoirError> {
        if out.len() > MAX_FRAMES * 2 || out.len() % 2 != 0 {
            return Err(ChoirError::InvalidStereoBuffer);
        }
        if out.is_empty() {
            return Ok(());
        }
        if !enabled {
            self.current.level = 0.0;
            out.fill(0.0);
            return Ok(());
        }
        if self.last.as_ref() != Some(frame) {
            self.target = Controls::from_frame(*frame);
            self.last = Some(*frame);
        }
        // Original oscillator ratios, no note/beat sequence or song source.
        const RATIOS: [f32; VOICES] = [1.0, 1.497, 2.037, 2.613, 4.093];
        const PANS: [f32; VOICES] = [-0.10, 0.37, -0.49, 0.66, -0.72];
        let inv_sr = 1.0 / SAMPLE_RATE as f32;
        for lr in out.chunks_exact_mut(2) {
            self.current.step(self.target);
            let s = self.current;
            let breath = sample(&self.wave, self.breath);
            self.breath = advance(
                self.breath,
                (0.063 + s.wet * 0.038 + s.tension * 0.032) * inv_sr,
            );
            let mut l = 0.0;
            let mut r = 0.0;
            let formant_amount = 0.16 + 0.31 * s.wet + 0.24 * s.fauna;
            for (i, p) in self.phase.iter_mut().enumerate() {
                let frequency = self.root * (RATIOS[i] + s.cold * i as f32 * 0.014)
                    + i as f32 * (1.0 - s.lock) * 0.29
                    + s.tension * i as f32 * 0.60
                    + breath * 0.09;
                let wave = sample(&self.wave, *p);
                let shifted = advance(*p, *p);
                let color = sample(&self.formant, shifted);
                // Reuse the doubled voice phase; do not restart or add
                // voices when ecology changes.
                let ecology = if s.fauna > 0.0 {
                    sample(&self.wave, shifted) * (0.27 * s.fauna)
                } else {
                    0.0
                };
                let layer = (wave + color * formant_amount + ecology)
                    * (0.17 / (1.0 + i as f32 * 0.36))
                    * (0.88 + 0.12 * breath);
                l += layer * (1.0 - PANS[i] * 0.51);
                r += layer * (1.0 + PANS[i] * 0.51);
                *p = advance(*p, frequency * inv_sr);
            }
            lr[0] = (l * s.level).clamp(-0.80, 0.80);
            lr[1] = (r * s.level).clamp(-0.80, 0.80);
        }
        Ok(())
    }
}

fn sample(table: &[f32; TABLE], p: f32) -> f32 {
    let x = p * TABLE as f32;
    let base = x as usize;
    let a = table[base & (TABLE - 1)];
    a + (table[(base + 1) & (TABLE - 1)] - a) * (x - base as f32)
}
fn advance(phase: f32, delta: f32) -> f32 {
    let x = phase + delta;
    if x >= 1.0 {
        x - 1.0
    } else {
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{powers::Age, Preset};

    #[test]
    fn bit_equal_split_and_seeded_resume_on_exact_sample_boundaries() {
        assert_eq!(SAMPLE_RATE, 48_000);
        let frame = observe(&World::new(83, Preset::Ring, 16).unwrap());
        let (mut a, mut b) = (ChoirStream::new(83), ChoirStream::new(83));
        let mut full = [0.0f32; MAX_FRAMES * 2];
        let mut split = full;
        a.render(&frame, &mut full, true).unwrap();
        b.render(&frame, &mut split[..1918], true).unwrap();
        b.render(&frame, &mut split[1918..], true).unwrap();
        assert_eq!(full, split);
        assert!(full.iter().all(|x| x.is_finite() && x.abs() < 0.30));
        assert!(full.iter().any(|x| x.abs() > 0.006));
        assert!(full.chunks_exact(2).any(|p| (p[0] - p[1]).abs() > 0.001));
        let mut wrong_seed = ChoirStream::new(84);
        wrong_seed.render(&frame, &mut split, true).unwrap();
        assert_ne!(full, split);
        a.reset();
        a.render(&frame, &mut split, true).unwrap();
        assert_eq!(full, split);
    }

    #[test]
    fn actual_live_ecology_changes_score_continuously_without_new_audio_state_on_disk() {
        use crate::journal::{Command, Journal, Receipt};
        let mut w = World::new(4507, Preset::BoxWorld, 32).unwrap();
        let mut journal = Journal::new(4507, Preset::BoxWorld, 32).unwrap();
        let empty = observe(&w);
        assert_eq!(empty.fauna_load, 0);
        let Receipt::Populated(admitted) = journal
            .commit(&mut w, Command::Populate { requested: 640 })
            .unwrap()
        else {
            panic!("native mass ecology did not admit living organisms");
        };
        let snapshot = w.canonical_bytes().unwrap();
        let dense = observe(&w);
        assert_eq!(w.canonical_bytes().unwrap(), snapshot);
        assert_eq!(w.population().unwrap().len(), usize::from(admitted));
        assert!(dense.fauna_load >= 32);
        assert_eq!((empty.count, dense.count), (0, 0));
        let (_, cold) = Journal::reopen(&journal.encode()).unwrap();
        assert_eq!(observe(&cold), dense);

        let (mut a, mut b, mut control) = (
            ChoirStream::new(4507),
            ChoirStream::new(4507),
            ChoirStream::new(4507),
        );
        let mut lead = [0.0; 8192];
        let mut unchanged = lead;
        let mut whole = lead;
        let mut split = lead;
        for stream in [&mut a, &mut b, &mut control] {
            stream.render(&empty, &mut lead, true).unwrap();
        }
        a.render(&dense, &mut whole, true).unwrap();
        b.render(&dense, &mut split[..1810], true).unwrap();
        b.render(&dense, &mut split[1810..], true).unwrap();
        control.render(&empty, &mut unchanged, true).unwrap();
        assert_eq!(whole, split);
        assert!(whole.iter().all(|x| x.is_finite() && x.abs() < 0.30));
        assert!((whole[0] - lead[8190]).abs() < 0.008);
        assert!((whole[1] - lead[8191]).abs() < 0.008);
        // Material signal must be stronger than floating-point noise.
        assert!(whole
            .iter()
            .zip(unchanged)
            .any(|(a, b)| (a - b).abs() > 0.001));
        a.render(&dense, &mut whole, false).unwrap();
        assert!(whole.iter().all(|&s| s == 0.0));
    }

    #[test]
    fn actual_authority_climate_changes_timbre_without_restarting_phase() {
        let mut w = World::new(83, Preset::Ring, 16).unwrap();
        let warm = observe(&w);
        w.set_age(0, Age::Frostveil).unwrap();
        let state = w.canonical_bytes().unwrap();
        let frost = observe(&w);
        assert_eq!(w.canonical_bytes().unwrap(), state);
        assert_ne!(warm, frost);
        let (mut a, mut b) = (ChoirStream::new(83), ChoirStream::new(83));
        let mut lead = [0.0f32; 8192];
        a.render(&warm, &mut lead, true).unwrap();
        b.render(&warm, &mut lead, true).unwrap();
        let mut unchanged = lead;
        let mut changed = lead;
        a.render(&warm, &mut unchanged, true).unwrap();
        b.render(&frost, &mut changed, true).unwrap();
        assert_ne!(unchanged, changed);
        assert!((changed[0] - lead[8190]).abs() < 0.008);
        assert!((changed[1] - lead[8191]).abs() < 0.008);
        assert!(changed.iter().all(|x| x.is_finite()));
        let mut invalid = [1.0f32; 3];
        assert_eq!(
            b.render(&frost, &mut invalid, true),
            Err(ChoirError::InvalidStereoBuffer)
        );
        assert_eq!(invalid, [1.0; 3]);
        b.render(&frost, &mut changed, false).unwrap();
        assert!(changed.iter().all(|&x| x == 0.0));
        b.render(&frost, &mut changed, true).unwrap();
        assert!(changed[0].abs() < 0.001 && changed[1].abs() < 0.001);
    }
}
