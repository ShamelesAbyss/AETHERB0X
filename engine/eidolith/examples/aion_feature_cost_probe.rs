//! Measure per-feature CPU tick latency and tracked memory costs in EIDOLITH v0.6.0 AION.
//! Run: `cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_feature_cost_probe`

use eidolith::aegis_governor::{AegisGovernor, AegisProfile, HostHardwareLimits};
use eidolith::atlas::{AtlasRegionKey, AtlasRequestPriority, AtlasStreamer, MemoryAtlasBackend};
use eidolith::chronos::{ChronosConfig, ChronosEntity, ChronosWorld, InterestPoint};
use eidolith::entropy::{EdgePolicy, EntropyCell, EntropyGeometry, EntropyMaterial, EntropyWorld};
use eidolith::genesis_alife::{GenesisConfig, GenesisRuntime, HabitatState, TrophicRole};
use eidolith::hyperion::{ChunkCoord, EntityId};
use eidolith::lumen_aion::{AionLight, EnvWeights, LumenAionPipeline, SpriteSubmission};
use eidolith::nexus::{NexusEngine, NexusSettingsV1};
use eidolith::oracle::{OracleProfiler, OracleTickRecord};
use std::sync::Arc;
use std::time::Instant;

fn main() {
    let ticks = 500u64;
    println!("=== EIDOLITH v0.6.0 AION FEATURE COST PROBE (ticks={ticks}) ===");

    // 1. NEXUS baseline
    let t0 = Instant::now();
    let mut nx = NexusEngine::initialize(NexusSettingsV1::minimal_headless(1)).unwrap();
    for i in 0..ticks {
        let _ = nx.advance_tick(i).unwrap();
    }
    let nx_us = t0.elapsed().as_micros() as f64 / ticks as f64;
    println!("feature=NEXUS tracked_bytes={} us_per_tick={nx_us:.3}", nx.tracked_bytes());

    // 2. AEGIS Governor
    let t0 = Instant::now();
    let mut ag = AegisGovernor::new(AegisProfile::Balanced, HostHardwareLimits::detect(64 * 1024 * 1024));
    for i in 0..ticks {
        let _ = ag.evaluate(i * 16_000, None, 0, 1024 * 1024);
    }
    let ag_us = t0.elapsed().as_micros() as f64 / ticks as f64;
    println!("feature=AEGIS tracked_bytes={} us_per_tick={ag_us:.3}", std::mem::size_of::<AegisGovernor>());

    // 3. CHRONOS (10 regions, 40 entities)
    let mut ch = ChronosWorld::new(ChronosConfig::standard(2)).unwrap();
    ch.set_observers(vec![InterestPoint {
        observer_id: 1, x: 0, y: 0, full_radius_chunks: 1, reduced_radius_chunks: 2, aggregate_radius_chunks: 4,
    }]);
    for rx in 0..10i32 {
        let c = ChunkCoord { x: rx, y: 0 };
        for e in 0..4u64 {
            ch.spawn_entity(c, ChronosEntity {
                id: EntityId(rx as u64 * 10 + e + 1), is_named: e == 0, species_id: 1, lineage_id: 1,
                energy: 100, irreversible_flags: 0, payload_tag: 0, local_x: e as i16, local_y: 0,
            }).unwrap();
        }
    }
    let t0 = Instant::now();
    for _ in 0..ticks {
        let _ = ch.step_tick(None).unwrap();
    }
    let ch_us = t0.elapsed().as_micros() as f64 / ticks as f64;
    println!("feature=CHRONOS tracked_bytes={} us_per_tick={ch_us:.3}", ch.tracked_bytes());

    // 4. ATLAS (serial fallback polling, 16 regions)
    let backend = Arc::new(MemoryAtlasBackend::new());
    let mut at = AtlasStreamer::new(3, 1, 1, 64 * 1024, 32, backend);
    at.force_worker_fallback();
    for rx in -8..8i32 {
        let _ = at.request_region(AtlasRegionKey { rx, ry: 0 }, AtlasRequestPriority::MotionPrefetch);
    }
    let t0 = Instant::now();
    for i in 0..ticks {
        let _ = at.request_region(AtlasRegionKey { rx: (i as i32 % 16) - 8, ry: 0 }, AtlasRequestPriority::CriticalVisible);
        let _ = at.poll(2);
    }
    let at_us = t0.elapsed().as_micros() as f64 / ticks as f64;
    println!("feature=ATLAS tracked_bytes={} us_per_tick={at_us:.3}", at.metrics.cache_bytes + at.metrics.dirty_bytes);

    // 5. LUMEN II CPU packet build (16 sprites, 2 lights)
    let mut lm = LumenAionPipeline::new(640, 360, 1024, 64 * 1024, 64 * 1024);
    let t0 = Instant::now();
    for _ in 0..ticks {
        lm.clear_submissions();
        lm.submit_light(AionLight { x: 100.0, y: 100.0, radius: 180.0, rgb: [1.0, 0.9, 0.7], intensity: 1.0 });
        lm.submit_light(AionLight { x: 300.0, y: 120.0, radius: 160.0, rgb: [0.6, 0.8, 1.0], intensity: 0.9 });
        for s in 0..16u32 {
            lm.submit_sprite(SpriteSubmission {
                tex_id: 1, layer: 1, x: (s * 24) as f32, y: 100.0, w: 20.0, h: 20.0,
                rgba: [0.8, 0.8, 0.8, 1.0], flags: 0,
            });
        }
        let _ = lm.build_frame_packets(0.0, 0.0, EnvWeights::default(), Some(180.0), &[(80.0, 60.0, 96.0, 140.0)], 0.016);
    }
    let lm_us = t0.elapsed().as_micros() as f64 / ticks as f64;
    println!("feature=LUMEN_II_CPU tracked_bytes={} us_per_tick={lm_us:.3}", lm.last_stats.resident_texture_bytes + lm.last_stats.upload_bytes_used);

    // 6. ENTROPY (16x16 grid)
    let mut en = EntropyWorld::new(16, 16, EntropyGeometry::TopDownPlanar, EdgePolicy::ClosedReflective, 8).unwrap();
    for y in 0..16 {
        for x in 0..16 {
            let mut c = EntropyCell::default();
            c.elevation_cm = (x + y) * 5;
            c.water_mu = if (x + y) < 8 { 500 } else { 0 };
            c.material = EntropyMaterial::Soil;
            c.erodible_mass_mu = 200;
            en.set_cell(x, y, c).unwrap();
        }
    }
    let t0 = Instant::now();
    for _ in 0..ticks {
        let _ = en.step_tick(None).unwrap();
    }
    let en_us = t0.elapsed().as_micros() as f64 / ticks as f64;
    println!("feature=ENTROPY_16x16 tracked_bytes={} us_per_tick={en_us:.3}", en.tracked_bytes());

    // 7. GENESIS ALife (16 founders, cap 32)
    let mut gc = GenesisConfig::standard(202);
    gc.max_population = 32;
    let mut gn = GenesisRuntime::new(gc).unwrap();
    gn.add_habitat(HabitatState {
        habitat_id: 1, temp_c: 20.0, moisture: 0.7, hazard: 0.0,
        food_stock: 600, food_regen_per_tick: 60, food_cap: 1000, carrying_capacity: 24,
        migrated_in: 0, migrated_out: 0, births: 0, deaths: 0,
    });
    for i in 0..16 {
        gn.spawn_founder(1, TrophicRole::Herbivore, 130, 0.7 + (i as f32) * 0.04, 20.0).unwrap();
    }
    let t0 = Instant::now();
    for _ in 0..ticks {
        let _ = gn.step_tick();
    }
    let gn_us = t0.elapsed().as_micros() as f64 / ticks as f64;
    println!("feature=GENESIS_ALIFE tracked_bytes={} us_per_tick={gn_us:.3}", gn.tracked_bytes());

    // 8. ORACLE (enabled, sampled stride=16)
    let mut or = OracleProfiler::new(true, 256, 16).unwrap();
    let t0 = Instant::now();
    for i in 0..ticks {
        or.record_tick(OracleTickRecord { tick: i, state_hash: i, ..Default::default() });
    }
    let or_us = t0.elapsed().as_micros() as f64 / ticks as f64;
    println!("feature=ORACLE_SAMPLED16 tracked_bytes={} us_per_tick={or_us:.3}", 256 * std::mem::size_of::<OracleTickRecord>());
    println!("FEATURE_COST_PROBE_COMPLETE");
}
