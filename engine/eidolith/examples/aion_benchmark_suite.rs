//! EIDOLITH v0.6.0 AION Benchmark Suite (p50/p95/p99/max latency, memory & ORACLE overhead).
//! Run: `cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_benchmark_suite`

use eidolith::aegis_governor::{AegisGovernor, AegisProfile, HostHardwareLimits, HostTelemetryInput};
use eidolith::atlas::{AtlasRegionKey, AtlasRequestPriority, AtlasStreamer, MemoryAtlasBackend};
use eidolith::chronos::{ChronosConfig, ChronosEntity, ChronosWorld, InterestPoint};
use eidolith::entropy::{EdgePolicy, EntropyCell, EntropyGeometry, EntropyMaterial, EntropyWorld};
use eidolith::genesis_alife::{GenesisConfig, GenesisRuntime, HabitatState, TrophicRole};
use eidolith::hyperion::{ChunkCoord, EntityId, HyperionExecutor};
use eidolith::lumen_aion::{AionLight, EnvWeights, LumenAionPipeline, SpriteSubmission};
use eidolith::nexus::{fnv1a_mix, NexusEngine, NexusSettingsV1};
use eidolith::oracle::{OracleProfiler, OracleTickRecord, SubsystemTimingsUs};
use eidolith::velocity::ThermalState;
use std::sync::Arc;
use std::time::Instant;

fn pct(sorted: &[u64], p: usize) -> u64 {
    if sorted.is_empty() { return 0; }
    let idx = (sorted.len() - 1) * p / 100;
    sorted[idx]
}

fn bench_mixed_8_systems(ticks: usize, workers: usize, oracle_stride: u32, oracle_on: bool) -> (u64, u64, Vec<u64>, u64) {
    let seed = 2026_0600_u64;
    let mut nx = NexusEngine::initialize(NexusSettingsV1::full_simulation(seed)).unwrap();
    let mut ag = AegisGovernor::new(AegisProfile::Balanced, HostHardwareLimits::detect(64 * 1024 * 1024));
    let mut ch = ChronosWorld::new(ChronosConfig::standard(seed)).unwrap();
    for rx in -1..=3i32 {
        ch.spawn_entity(ChunkCoord { x: rx, y: 0 }, ChronosEntity {
            id: EntityId((rx + 10) as u64 * 10 + 1), is_named: true, species_id: 1, lineage_id: 1,
            energy: 250, irreversible_flags: 0, payload_tag: 1, local_x: 0, local_y: 0,
        }).unwrap();
    }
    ch.set_observers(vec![InterestPoint {
        observer_id: 1, x: 0, y: 0, full_radius_chunks: 1, reduced_radius_chunks: 2, aggregate_radius_chunks: 5,
    }]);
    let backend = Arc::new(MemoryAtlasBackend::new());
    let mut at = AtlasStreamer::new(seed, 1, 1, 64 * 1024, 32, backend);
    at.force_worker_fallback();
    let mut en = EntropyWorld::new(16, 16, EntropyGeometry::TopDownPlanar, EdgePolicy::ClosedReflective, 8).unwrap();
    for y in 0..16 {
        for x in 0..16 {
            let mut c = EntropyCell::default();
            c.elevation_cm = (x + y) * 5;
            c.water_mu = if (x + y) < 8 { 400 } else { 0 };
            c.material = EntropyMaterial::Soil;
            c.erodible_mass_mu = 200;
            en.set_cell(x, y, c).unwrap();
        }
    }
    let mut gc = GenesisConfig::standard(202);
    gc.max_population = 32;
    let mut gn = GenesisRuntime::new(gc).unwrap();
    gn.add_habitat(HabitatState {
        habitat_id: 1, temp_c: 20.0, moisture: 0.7, hazard: 0.0,
        food_stock: 600, food_regen_per_tick: 60, food_cap: 1000, carrying_capacity: 24,
        migrated_in: 0, migrated_out: 0, births: 0, deaths: 0,
    });
    for i in 0..10 {
        gn.spawn_founder(1, TrophicRole::Herbivore, 130, 0.8 + (i as f32) * 0.04, 20.0).unwrap();
    }
    let mut lm = LumenAionPipeline::new(640, 360, 1024, 32 * 1024, 32 * 1024);
    let mut or = OracleProfiler::new(oracle_on, 512, oracle_stride).unwrap();
    let mut exec = if workers > 1 { Some(HyperionExecutor::new(workers, 64).unwrap()) } else { None };

    let mut samples = Vec::with_capacity(ticks);
    let t_wall = Instant::now();
    for i in 0..ticks {
        let t0 = Instant::now();
        ch.step_tick(exec.as_mut()).unwrap();
        let _ = at.request_region(AtlasRegionKey { rx: (i as i32 % 8) - 4, ry: 0 }, AtlasRequestPriority::MotionPrefetch);
        let _ = at.poll(2);
        en.step_tick(exec.as_mut()).unwrap();
        let _ = gn.step_tick();
        lm.clear_submissions();
        lm.submit_light(AionLight { x: 100.0, y: 100.0, radius: 180.0, rgb: [1.0, 0.9, 0.7], intensity: 1.0 });
        for s in 0..8u32 {
            lm.submit_sprite(SpriteSubmission {
                tex_id: 1, layer: 1, x: (s * 24) as f32, y: 100.0, w: 20.0, h: 20.0,
                rgba: [0.8, 0.8, 0.8, 1.0], flags: 0,
            });
        }
        let _ = lm.build_frame_packets(0.0, 0.0, EnvWeights::default(), Some(180.0), &[], 0.016);
        let _ = ag.evaluate(
            (i as u64) * 16_000,
            Some(HostTelemetryInput { timestamp_us: (i as u64) * 16_000, thermal: Some(ThermalState::Nominal), ..Default::default() }),
            0, 1024,
        );
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        fnv1a_mix(&mut h, &ch.state_hash().to_le_bytes());
        fnv1a_mix(&mut h, &en.state_hash().to_le_bytes());
        fnv1a_mix(&mut h, &gn.state_hash().to_le_bytes());
        let snap = nx.advance_tick(h).unwrap();
        let dt_us = t0.elapsed().as_micros() as u64;
        samples.push(dt_us);
        if oracle_on && (i as u32 % oracle_stride == 0) {
            or.record_tick(OracleTickRecord {
                tick: snap.tick, state_hash: snap.state_hash,
                timings: SubsystemTimingsUs { total_tick_us: dt_us, ..Default::default() },
                ..Default::default()
            });
        }
    }
    let wall_us = t_wall.elapsed().as_micros() as u64;
    let peak_bytes = (ch.tracked_bytes() + at.metrics.cache_bytes + at.metrics.dirty_bytes
        + en.tracked_bytes() + gn.tracked_bytes() + lm.last_stats.resident_texture_bytes) as u64;
    if let Some(e) = exec { e.shutdown(); }
    (nx.state_hash(), wall_us, samples, peak_bytes)
}

fn main() {
    let ticks = 500usize;
    println!("=== EIDOLITH v0.6.0 AION BENCHMARK SUITE (ticks={ticks}) ===");
    // 1. Worker scaling & parity
    let mut h_ref = 0u64;
    for &w in &[1usize, 2, 4, 8] {
        let (h, wall_us, mut s, mem) = bench_mixed_8_systems(ticks, w, 16, false);
        s.sort_unstable();
        if w == 1 { h_ref = h; } else { assert_eq!(h_ref, h); }
        let tps = ticks as f64 / (wall_us as f64 / 1_000_000.0);
        println!(
            "AION_MIXED workers={w} wall_us={wall_us} tps={tps:.1} p50={}us p95={}us p99={}us max={}us tracked_bytes={mem} hash={h:016x}",
            pct(&s, 50), pct(&s, 95), pct(&s, 99), *s.last().unwrap_or(&0)
        );
    }
    // 2. Real-workload ORACLE overhead (stride=16 vs disabled)
    let (h_off, wall_off, _, _) = bench_mixed_8_systems(ticks, 1, 16, false);
    let (h_on, wall_on, _, _) = bench_mixed_8_systems(ticks, 1, 16, true);
    assert_eq!(h_off, h_on);
    let oh_pct = ((wall_on as f64 - wall_off as f64) / wall_off.max(1) as f64) * 100.0;
    println!("ORACLE_OVERHEAD_STRIDE16 disabled_us={wall_off} enabled_us={wall_on} delta={oh_pct:+.2}% parity=PASS");
    println!("AION_BENCHMARK_SUITE_COMPLETE");
}
