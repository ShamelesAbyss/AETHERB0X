//! Read-only scene observation and bounded ORACLE evidence. Presentation
//! metrics stay unavailable without observations from the device itself.
use crate::{civilizations::EventKind, World};
use eidolith::oracle::{MetricValue, OracleFlightRecorder, OracleTickRecord};
use std::{
    collections::VecDeque,
    fmt::{self, Write},
};

const ROWS: usize = 64;
const HISTORY: usize = 24;
const TERRAIN_SIDE: usize = 16;
const MAX_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportError {
    pub required: usize,
    pub limit: usize,
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "observatory needs {} bytes; export limit is {}",
            self.required, self.limit
        )
    }
}
impl std::error::Error for ExportError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    pub tick: u64,
    pub side: u16,
    pub towns: usize,
    pub residents: usize,
    pub creatures: usize,
    pub terrain_samples: usize,
    pub wet_samples: usize,
    pub fire_samples: usize,
    pub lava_samples: usize,
    pub vegetation_samples: usize,
    /// Visual/evidence fingerprint, not a full world/save hash.
    pub observation_hash: u64,
}

pub fn scene(world: &World) -> Scene {
    let civ = world.civilizations();
    let creatures = world.bestiary().individuals();
    let mut s = Scene {
        tick: world.tick(),
        side: world.side(),
        towns: civ.towns().iter().filter(|t| t.residents > 0).count(),
        residents: civ.workers().len(),
        creatures: creatures.len(),
        terrain_samples: 0,
        wet_samples: 0,
        fire_samples: 0,
        lava_samples: 0,
        vegetation_samples: 0,
        observation_hash: 0,
    };
    let mut h = 0xcbf29ce484222325u64;
    let mut mix = |v: u64| {
        h = (h ^ v).wrapping_mul(0x100000001b3);
    };
    mix(s.tick);
    mix(u64::from(s.side));
    mix(civ.state_hash());
    for e in creatures {
        mix(e.id);
        mix(e.kind as u64);
        mix(u64::from(e.x));
        mix(u64::from(e.y));
    }
    let bins = usize::from(s.side).min(TERRAIN_SIDE);
    for row in 0..bins {
        let y = ((2 * row + 1) * usize::from(s.side) / (2 * bins)) as u16;
        for col in 0..bins {
            let x = ((2 * col + 1) * usize::from(s.side) / (2 * bins)) as u16;
            if let Some(c) = world.cell(x, y) {
                s.terrain_samples += 1;
                s.wet_samples += usize::from(c.water_mu > 0);
                s.fire_samples += usize::from(c.burning);
                s.lava_samples += usize::from(c.lava_mu > 0);
                s.vegetation_samples += usize::from(c.vegetation_mu > 0);
                for val in [
                    u64::from(c.material as u8),
                    c.elevation_cm as u64,
                    c.water_mu.into(),
                    c.lava_mu.into(),
                    c.vegetation_mu.into(),
                    u64::from(c.burning),
                ] {
                    mix(val);
                }
            }
        }
    }
    s.observation_hash = h;
    s
}

fn label(e: EventKind) -> &'static str {
    match e {
        EventKind::Founded => "founded",
        EventKind::Birth => "birth",
        EventKind::House => "house",
        EventKind::Trade => "trade",
        EventKind::War => "war",
        EventKind::Truce => "truce",
        EventKind::Strike => "strike",
        EventKind::Lost => "lost",
    }
}

/// Latest actual civic receipts, newest first, never inferred from scene counters.
pub fn chronicle(world: &World) -> String {
    let mut result = String::new();
    for e in world.civilizations().events().rev().take(HISTORY) {
        let _ = writeln!(
            result,
            "tick {} | {} | town {} | other {} | value {}",
            e.tick,
            label(e.kind),
            e.town,
            e.other,
            e.value
        );
    }
    result
}

pub struct Observatory {
    oracle: OracleFlightRecorder,
    facts: VecDeque<(Scene, Option<u64>)>,
}
impl Default for Observatory {
    fn default() -> Self {
        Self::new()
    }
}
impl Observatory {
    pub fn new() -> Self {
        Self {
            oracle: OracleFlightRecorder::new(ROWS).expect("validated fixed ORACLE capacity"),
            facts: VecDeque::with_capacity(ROWS),
        }
    }

    /// Record a completed tick. Pass only measured CPU tick duration, if present.
    /// The first receipt for a tick is authoritative; duplicates/rewinds are skipped.
    pub fn record(&mut self, world: &World, cpu_tick_us: Option<u64>) {
        if world.tick() == 0 || self.oracle.latest().is_some_and(|r| r.tick >= world.tick()) {
            return;
        }
        let s = scene(world);
        let mut rec = OracleTickRecord {
            tick: s.tick,
            state_hash: s.observation_hash,
            ..Default::default()
        };
        if let Some(us) = cpu_tick_us {
            rec.timings.total_tick_us = us;
        }
        rec.gpu_timestamp_us = MetricValue::Unavailable("no_gpu_timestamp_query");
        rec.present_fps = MetricValue::Unavailable("no_swapchain_present_timestamps");
        self.oracle.push(rec);
        if self.facts.len() == ROWS {
            self.facts.pop_front();
        }
        self.facts.push_back((s, cpu_tick_us));
    }

    pub fn json(&self, world: &World, max_bytes: usize) -> Result<String, ExportError> {
        let s = scene(world);
        let mut out=format!(
            "{{\"schema\":\"aetherbox-observatory.v1\",\"scene\":{{\"tick\":{},\"side\":{},\"live_towns\":{},\"residents\":{},\"creatures\":{},\"observation_hash\":\"{:016x}\",\"terrain_sample\":{{\"method\":\"fixed_evenly_spaced_centers\",\"count\":{},\"wet\":{},\"fire\":{},\"lava\":{},\"vegetation\":{}}}}},\"oracle\":{{\"retained_rows\":{},\"total_records\":{},\"latest_completed_tick\":",
            s.tick,s.side,s.towns,s.residents,s.creatures,s.observation_hash,s.terrain_samples,s.wet_samples,
            s.fire_samples,s.lava_samples,s.vegetation_samples,self.oracle.len(),self.oracle.total_recorded());
        if let Some(latest) = self.oracle.latest() {
            let _ = write!(out, "{}", latest.tick);
        } else {
            out.push_str("null");
        }
        out.push_str(",\"latest_cpu_tick_us\":");
        if let Some(us) = self.facts.back().and_then(|(_, us)| *us) {
            let _ = write!(out, "{{\"status\":\"OBSERVED\",\"value\":{us}}}");
        } else {
            out.push_str("{\"status\":\"UNMEASURED\",\"value\":null}");
        }
        out.push_str(",\"gpu_timestamp_us\":{\"status\":\"UNMEASURED\",\"value\":null},\"present_fps\":{\"status\":\"UNMEASURED\",\"value\":null},\"panel_scanout\":{\"status\":\"UNMEASURED\",\"value\":null}},\"chronicle\":[");
        for (i, e) in world
            .civilizations()
            .events()
            .rev()
            .take(HISTORY)
            .enumerate()
        {
            if i != 0 {
                out.push(',');
            }
            let _ = write!(
                out,
                "{{\"tick\":{},\"kind\":\"{}\",\"town\":{},\"other\":{},\"value\":{}}}",
                e.tick,
                label(e.kind),
                e.town,
                e.other,
                e.value
            );
        }
        out.push_str("]}");
        fit(out, max_bytes)
    }

    pub fn csv(&self, max_bytes: usize) -> Result<String, ExportError> {
        let mut out=String::from("tick,observation_hash,live_towns,residents,creatures,terrain_samples,wet_samples,fire_samples,lava_samples,vegetation_samples,cpu_tick_status,cpu_tick_us,gpu_status,present_fps_status,panel_scanout_status\n");
        for (oracle, (s, cpu)) in self.oracle.iter_chronological().zip(&self.facts) {
            let (status, value) = cpu.map_or(("UNMEASURED", String::new()), |us| {
                ("OBSERVED", us.to_string())
            });
            let _ = writeln!(
                out,
                "{},{:016x},{},{},{},{},{},{},{},{},{},{},UNMEASURED,UNMEASURED,UNMEASURED",
                oracle.tick,
                oracle.state_hash,
                s.towns,
                s.residents,
                s.creatures,
                s.terrain_samples,
                s.wet_samples,
                s.fire_samples,
                s.lava_samples,
                s.vegetation_samples,
                status,
                value
            );
        }
        fit(out, max_bytes)
    }
}

fn fit(out: String, max_bytes: usize) -> Result<String, ExportError> {
    let limit = max_bytes.min(MAX_BYTES);
    if out.len() > limit {
        Err(ExportError {
            required: out.len(),
            limit,
        })
    } else {
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{bestiary::Kind, civilizations::Culture, Preset};

    fn game() -> World {
        let mut w = World::new(42, Preset::Continents, 32).unwrap();
        let town = (0..w.side())
            .flat_map(|x| (0..w.side()).map(move |y| (x, y)))
            .find(|&(x, y)| {
                w.cell(x, y).is_some_and(|c| {
                    c.water_mu <= 32
                        && c.lava_mu == 0
                        && c.material.is_solid()
                        && !c.burning
                        && c.temp_d10 <= Culture::Dawnfolk.traits().heat_limit
                })
            })
            .unwrap();
        assert_eq!(w.found(Culture::Dawnfolk, town.0, town.1), Some(1));
        let spawn = (0..w.side())
            .flat_map(|x| (0..w.side()).map(move |y| (x, y)))
            .find_map(|(x, y)| {
                Kind::ALL
                    .into_iter()
                    .find(|k| w.cell(x, y).is_some_and(|c| k.suitable(c)))
                    .map(|k| (k, x, y))
            })
            .unwrap();
        assert!(w.spawn(spawn.0, spawn.1, spawn.2).is_ok());
        w
    }

    #[test]
    fn live_counts_and_chronicle_do_not_mutate_world_or_conflate_hardware() {
        let mut w = game();
        let mut a = Observatory::new();
        a.record(&w, Some(47)); // tick zero is not a completed simulation observation.
        w.advance().unwrap();
        a.record(&w, None);
        a.record(&w, Some(12)); // no duplicate or later measurement rewriting.
        let before = w.canonical_bytes().unwrap();
        let sample = scene(&w);
        assert_eq!(
            (
                sample.towns,
                sample.residents,
                sample.creatures,
                sample.terrain_samples
            ),
            (1, 3, 1, 256)
        );
        let json = a.json(&w, 64 * 1024).unwrap();
        assert!(json.contains("\"kind\":\"founded\"") && json.contains("\"total_records\":1"));
        assert!(json.contains("\"latest_cpu_tick_us\":{\"status\":\"UNMEASURED\",\"value\":null}"));
        assert!(json.contains("\"panel_scanout\":{\"status\":\"UNMEASURED\",\"value\":null}"));
        assert!(chronicle(&w).contains("founded | town 1"));
        assert_eq!(before, w.canonical_bytes().unwrap());
        assert!(a.json(&w, 12).is_err());
        assert!(a.csv(12).is_err());
    }

    #[test]
    fn record_wrap_is_bounded_chronological_and_observed_zero_is_distinct() {
        let mut w = game();
        let mut a = Observatory::new();
        let mut b = Observatory::new();
        for _ in 0..=ROWS {
            w.advance().unwrap();
            a.record(&w, Some(0));
            b.record(&w, Some(0));
        }
        let csv = a.csv(MAX_BYTES).unwrap();
        assert_eq!(csv.lines().count(), ROWS + 1);
        assert!(csv.lines().nth(1).unwrap().starts_with("2,"));
        assert!(csv
            .lines()
            .last()
            .unwrap()
            .contains(",OBSERVED,0,UNMEASURED,UNMEASURED,UNMEASURED"));
        assert_eq!(csv, b.csv(MAX_BYTES).unwrap());
        assert_eq!(
            a.json(&w, MAX_BYTES).unwrap(),
            b.json(&w, MAX_BYTES).unwrap()
        );
    }
}
