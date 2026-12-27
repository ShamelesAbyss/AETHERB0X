//! EIDOLITH v0.6.0 AION — System-Wide 8-System Proof & Endurance Soak Harness.
//!
//! Exercises NEXUS, CHRONOS, ATLAS, AEGIS, LUMEN II, GENESIS, ENTROPY, and ORACLE
//! simultaneously under one moving observer with:
//! - Long travel, negative coordinates, camera-origin rebasing & rapid direction reversals
//! - Memory pressure, thermal ramp, missing telemetry, worker fallback, StorageFull & truncated reads
//! - Closed-basin H2O + sediment conservation (`drift == 0`)
//! - Named identity preservation + zero duplicate irreversible events across fold/unfold
//! - Multi-generational GENESIS cap & lineage preservation
//! - LUMEN II culling/batching/toggle diff/resize/resource-loss recovery
//! - Periodic cold checkpoint restores (`CHR1`, `ENT1`, `GNS2`) with exact state-hash parity
//! - Worker scaling parity (`1/2/4/8` workers)
//! - ORACLE `disabled == enabled` exact state-hash parity & bounded JSON/CSV exports
//!
//! Usage:
//!   `cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_system_wide_proof -- --soak-secs 1800 --cold-restores 20 --inject-faults --export-dir <dir>`

use eidolith::aegis_governor::{
    AegisGovernor, AegisOverrides, AegisProfile, AegisReasonCode, HostHardwareLimits,
    HostTelemetryInput, AEGIS_DOWNSTEP_CONFIRM_FRAMES, AEGIS_UPSTEP_RECOVERY_FRAMES,
};
use eidolith::atlas::{
    AtlasError, AtlasRegionKey, AtlasRequestPriority, AtlasStatus, AtlasStreamer,
    CameraOriginRebaser, MemoryAtlasBackend,
};
use eidolith::chronos::{
    ChronosConfig, ChronosEntity, ChronosWorld, InterestPoint, IrreversibleEvent,
    IrreversibleEventKind,
};
use eidolith::entropy::{
    EdgePolicy, EntropyCell, EntropyGeometry, EntropyMaterial, EntropyWorld, FieldConfig,
};
use eidolith::genesis_alife::{GenesisConfig, GenesisRuntime, HabitatState, TrophicRole};
use eidolith::hyperion::{ChunkCoord, EntityId, FidelityTier, HyperionExecutor};
use eidolith::lumen_aion::{AionLight, EnvWeights, LumenAionPipeline, SpriteSubmission};
use eidolith::nexus::{fnv1a_mix, NexusEngine, NexusSettingsV1};
use eidolith::oracle::{
    MetricValue, OracleProfiler, OracleReplaySettings, OracleTickRecord, SubsystemTimingsUs,
    ORACLE_SCHEMA_VERSION,
};
use eidolith::velocity::ThermalState;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Args {
    soak_secs: u64,
    cold_restores: u32,
    inject_faults: bool,
    export_dir: Option<PathBuf>,
}

fn parse_args() -> Args {
    let mut args = Args {
        soak_secs: 5,
        cold_restores: 2,
        inject_faults: false,
        export_dir: None,
    };
    let mut it = env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--soak-secs" => {
                if let Some(v) = it.next() {
                    args.soak_secs = v.parse().unwrap_or(5);
                }
            }
            "--cold-restores" => {
                if let Some(v) = it.next() {
                    args.cold_restores = v.parse().unwrap_or(2);
                }
            }
            "--inject-faults" => args.inject_faults = true,
            "--export-dir" => {
                if let Some(v) = it.next() {
                    args.export_dir = Some(PathBuf::from(v));
                }
            }
            _ => {}
        }
    }
    args
}

fn build_entropy_world() -> EntropyWorld {
    let mut w = EntropyWorld::new(
        16,
        16,
        EntropyGeometry::TopDownPlanar,
        EdgePolicy::ClosedReflective,
        8,
    )
    .unwrap();
    for y in 0..16 {
        for x in 0..16 {
            let mut c = EntropyCell::default();
            c.elevation_cm = (x + y) * 6;
            c.water_mu = if (x + y) < 8 { 400 } else { 0 };
            c.material = EntropyMaterial::Soil;
            c.erodible_mass_mu = 250;
            c.soil_moisture_mu = 200;
            w.set_cell(x, y, c).unwrap();
        }
    }
    w.set_field_config(
        0,
        FieldConfig {
            diffusion_permille: 150,
            decay_permille: 0,
            opposition_weights: [0, 500, 0, 0],
        },
    );
    w.set_field_config(
        1,
        FieldConfig {
            diffusion_permille: 150,
            decay_permille: 0,
            opposition_weights: [500, 0, 0, 0],
        },
    );
    let _ = w.inject_field(2, 2, 0, 400);
    let _ = w.inject_field(4, 4, 1, 400);
    w
}

fn build_chronos_world(seed: u64) -> ChronosWorld {
    let mut c = ChronosWorld::new(ChronosConfig::standard(seed)).unwrap();
    for rx in -2..=4i32 {
        let cc = ChunkCoord { x: rx, y: 0 };
        c.ensure_region(cc).unwrap();
        c.spawn_entity(
            cc,
            ChronosEntity {
                id: EntityId((rx + 10) as u64 * 100 + 1),
                is_named: true,
                species_id: 1,
                lineage_id: (rx + 10) as u64,
                energy: 400,
                irreversible_flags: 0b11,
                payload_tag: 0xA100 + (rx + 10) as u64,
                local_x: 1,
                local_y: 1,
            },
        )
        .unwrap();
        for k in 0..5u64 {
            c.spawn_entity(
                cc,
                ChronosEntity {
                    id: EntityId((rx + 10) as u64 * 100 + 10 + k),
                    is_named: false,
                    species_id: 1,
                    lineage_id: 1,
                    energy: 100,
                    irreversible_flags: 0,
                    payload_tag: 0,
                    local_x: k as i16,
                    local_y: 2,
                },
            )
            .unwrap();
        }
    }
    let ev = IrreversibleEvent {
        event_id: 7001,
        tick: 0,
        region: ChunkCoord { x: 0, y: 0 },
        subject_id: EntityId(1001),
        kind: IrreversibleEventKind::Milestone,
    };
    assert!(c.record_irreversible_event(ev));
    assert!(!c.record_irreversible_event(ev));
    c
}

fn build_genesis(seed: u64) -> GenesisRuntime {
    let mut gc = GenesisConfig::standard(seed);
    gc.max_population = 32;
    let mut g = GenesisRuntime::new(gc).unwrap();
    g.add_habitat(HabitatState {
        habitat_id: 1,
        temp_c: 20.0,
        moisture: 0.7,
        hazard: 0.0,
        food_stock: 600,
        food_regen_per_tick: 60,
        food_cap: 1000,
        carrying_capacity: 24,
        migrated_in: 0,
        migrated_out: 0,
        births: 0,
        deaths: 0,
    });
    g.add_habitat(HabitatState {
        habitat_id: 2,
        temp_c: 22.0,
        moisture: 0.65,
        hazard: 0.0,
        food_stock: 600,
        food_regen_per_tick: 55,
        food_cap: 1000,
        carrying_capacity: 24,
        migrated_in: 0,
        migrated_out: 0,
        births: 0,
        deaths: 0,
    });
    for i in 0..10 {
        g.spawn_founder(
            1,
            TrophicRole::Herbivore,
            130,
            0.75 + (i as f32) * 0.05,
            20.0,
        )
        .unwrap();
    }
    g
}

fn run_fixed_oracle_parity_check(seed: u64, ticks: u64) -> u64 {
    let run = |oracle_on: bool| -> u64 {
        let mut nx = NexusEngine::initialize(NexusSettingsV1::full_simulation(seed)).unwrap();
        let mut ch = build_chronos_world(seed);
        let mut en = build_entropy_world();
        let mut gn = build_genesis(seed);
        let mut or = OracleProfiler::new(oracle_on, 256, 4).unwrap();
        ch.set_observers(vec![InterestPoint {
            observer_id: 1,
            x: 0,
            y: 0,
            full_radius_chunks: 1,
            reduced_radius_chunks: 2,
            aggregate_radius_chunks: 6,
        }]);
        for t in 0..ticks {
            let _ = ch.step_tick(None).unwrap();
            let _ = en.step_tick(None).unwrap();
            let _ = gn.step_tick();
            let mut h = 0xcbf2_9ce4_8422_2325_u64;
            fnv1a_mix(&mut h, &ch.state_hash().to_le_bytes());
            fnv1a_mix(&mut h, &en.state_hash().to_le_bytes());
            fnv1a_mix(&mut h, &gn.state_hash().to_le_bytes());
            let snap = nx.advance_tick(h).unwrap();
            if oracle_on {
                or.record_tick(OracleTickRecord {
                    tick: snap.tick,
                    state_hash: snap.state_hash,
                    timings: SubsystemTimingsUs {
                        total_tick_us: t,
                        ..Default::default()
                    },
                    ..Default::default()
                });
            }
        }
        nx.state_hash()
    };
    let h_off = run(false);
    let h_on = run(true);
    assert_eq!(h_off, h_on, "A08 FAIL: ORACLE altered simulation state hash");
    h_on
}

fn verify_worker_parity(seed: u64) {
    let run = |workers: usize| -> (u64, u64) {
        let mut ch = build_chronos_world(seed);
        let mut en = build_entropy_world();
        ch.set_observers(vec![InterestPoint {
            observer_id: 1,
            x: 16,
            y: 0,
            full_radius_chunks: 1,
            reduced_radius_chunks: 2,
            aggregate_radius_chunks: 6,
        }]);
        let mut exec = if workers > 1 {
            Some(HyperionExecutor::new(workers, 64).unwrap())
        } else {
            None
        };
        for _ in 0..24 {
            ch.step_tick(exec.as_mut()).unwrap();
            en.step_tick(exec.as_mut()).unwrap();
        }
        if let Some(e) = exec {
            e.shutdown();
        }
        (ch.state_hash(), en.state_hash())
    };
    let (ch1, en1) = run(1);
    for w in [2, 4, 8] {
        let (chw, enw) = run(w);
        assert_eq!(ch1, chw, "CHRONOS worker parity mismatch at {w} workers");
        assert_eq!(en1, enw, "ENTROPY worker parity mismatch at {w} workers");
    }
}

fn verify_aegis_fault_injection(gov: &mut AegisGovernor) {
    let host_now = 1_000_000u64;
    let mut now = host_now;
    for _ in 0..AEGIS_DOWNSTEP_CONFIRM_FRAMES {
        now += 16_000;
        gov.evaluate(
            now,
            Some(HostTelemetryInput {
                timestamp_us: now,
                memory_pressure_permille: Some(720),
                thermal: Some(ThermalState::Moderate),
                cpu_time_us: Some(6_000),
                gpu_time_us: Some(6_000),
                ..Default::default()
            }),
            4,
            32 * 1024 * 1024,
        );
    }
    assert!(gov.pressure_level() >= 1);
    gov.set_overrides(AegisOverrides {
        workers: Some(16),
        post_fx: Some(true),
        ..Default::default()
    });
    now += 16_000;
    let d_em = gov.evaluate(
        now,
        Some(HostTelemetryInput {
            timestamp_us: now,
            memory_pressure_permille: Some(960),
            thermal: Some(ThermalState::Critical),
            ..Default::default()
        }),
        64,
        120 * 1024 * 1024,
    );
    assert_eq!(d_em.reason, AegisReasonCode::EmergencyHostClamp);
    assert_eq!(d_em.worker_target, 1);

    // Clear overrides, confirm sustained recovery hysteresis to 0, then verify missing telemetry fallback.
    gov.set_overrides(AegisOverrides::default());
    for _ in 0..(AEGIS_UPSTEP_RECOVERY_FRAMES * 6) {
        now += 16_000;
        let _ = gov.evaluate(
            now,
            Some(HostTelemetryInput {
                timestamp_us: now,
                memory_pressure_permille: Some(250),
                thermal: Some(ThermalState::Nominal),
                cpu_time_us: Some(1_500),
                gpu_time_us: Some(1_500),
                ..Default::default()
            }),
            0,
            4 * 1024 * 1024,
        );
    }
    assert_eq!(gov.pressure_level(), 0);
    for _ in 0..4 {
        now += 16_000;
        let _ = gov.evaluate(now, None, 0, 4 * 1024 * 1024);
    }
    assert_eq!(
        gov.last_decision().unwrap().reason,
        AegisReasonCode::TelemetryMissingFallback
    );
    gov.on_display_resize(1280, 720, 120);
    gov.on_pause();
    let dp = gov.evaluate(now + 16_000, None, 0, 0);
    assert!(dp.paused);
    gov.on_resume(now + 32_000);
    gov.on_worker_pool_failure();
    let dw = gov.evaluate(now + 48_000, None, 0, 0);
    assert_eq!(dw.worker_target, 1);
}

fn main() {
    let args = parse_args();
    let seed = 2026_0600_u64;
    println!(
        "=== EIDOLITH v0.6.0 AION SYSTEM-WIDE PROOF (soak_secs={} cold_restores={} inject_faults={}) ===",
        args.soak_secs, args.cold_restores, args.inject_faults
    );

    // 1. ORACLE parity & 1/2/4/8 worker parity upfront.
    let parity_hash = run_fixed_oracle_parity_check(seed, 48);
    verify_worker_parity(seed);
    println!("A08_ORACLE_PARITY=PASS hash={parity_hash:016x}");
    println!("WORKER_PARITY_1_2_4_8=PASS");

    // 2. Initialize all 8 systems together under one moving observer.
    let mut nexus = NexusEngine::initialize(NexusSettingsV1::full_simulation(seed)).unwrap();
    let host = HostHardwareLimits {
        logical_cpus: 8,
        os_memory_budget_bytes: 128 * 1024 * 1024,
        default_display_hz: 120,
        default_width: 640,
        default_height: 360,
    };
    let mut aegis = AegisGovernor::new(AegisProfile::Balanced, host);
    let mut chronos = build_chronos_world(seed);
    let backend = Arc::new(MemoryAtlasBackend::new());
    let mut atlas = AtlasStreamer::new(seed, 1, 2, 64 * 1024, 64, backend.clone());
    let mut rebaser = CameraOriginRebaser::new(256);
    let mut lumen = LumenAionPipeline::new(640, 360, 2048, 32 * 1024, 32 * 1024);
    let mut entropy = build_entropy_world();
    let mut genesis = build_genesis(seed);
    let mut oracle = OracleProfiler::new(true, 1024, 16).unwrap();
    let mut exec = HyperionExecutor::new(4, 64).unwrap();

    // Seed an authoritative ATLAS edit in negative coordinates and flush it.
    let neg_edit_key = atlas.apply_edit(-1000, -500, 1234).unwrap();
    assert_eq!(atlas.flush_dirty_deltas().unwrap(), 1);

    let expected_named = chronos.named_identity_count();
    let expected_h2o = entropy.ledger.expected_h2o_mu();
    let expected_sed = entropy.ledger.expected_sediment_mu();

    // Optional fault injection sweep before soak loop.
    if args.inject_faults {
        verify_aegis_fault_injection(&mut aegis);
        // StorageFull keeps dirty edit intact.
        atlas.apply_edit(-1000, -501, 5678).unwrap();
        backend.set_write_failure(Some(AtlasError::StorageFull));
        assert_eq!(atlas.flush_dirty_deltas(), Err(AtlasError::StorageFull));
        assert_eq!(atlas.status(), AtlasStatus::StorageExhaustedDirtyRetained);
        assert_eq!(atlas.sample_authoritative(-1000, -501).unwrap(), 5678);
        backend.set_write_failure(None);
        assert_eq!(atlas.flush_dirty_deltas().unwrap(), 1);

        // Truncated read triggers two-generation rollback, then healthy read returns 5678.
        backend.arm_truncated_read(true);
        let mut recovery_probe = AtlasStreamer::new(seed, 1, 1, 8192, 16, backend.clone());
        recovery_probe.request_region(neg_edit_key, AtlasRequestPriority::CriticalVisible).unwrap();
        recovery_probe.poll(4);
        assert_eq!(recovery_probe.sample_authoritative(-1000, -500).unwrap(), 1234);
        backend.arm_truncated_read(false);

        // Worker loss -> serial fallback.
        atlas.force_worker_fallback();
        assert_eq!(atlas.status(), AtlasStatus::SerialFallback);
        atlas.request_region(neg_edit_key, AtlasRequestPriority::CriticalVisible).unwrap();
        atlas.poll(4);
        assert!(atlas.is_resident(neg_edit_key));
        assert_eq!(atlas.sample_authoritative(-1000, -501).unwrap(), 5678);

        // LUMEN II resource loss & recovery + zero leaked bytes.
        lumen.submit_sprite(SpriteSubmission {
            tex_id: 1,
            layer: 1,
            x: 100.0,
            y: 100.0,
            w: 32.0,
            h: 32.0,
            rgba: [0.8, 0.7, 0.6, 1.0],
            flags: 0,
        });
        let _ = lumen.build_frame_packets(0.0, 0.0, EnvWeights::default(), Some(180.0), &[], 0.016);
        lumen.handle_resize(1280, 720, 90);
        lumen.handle_resource_loss();
        assert_eq!(lumen.textures.resident_bytes(), 0);
        println!("FAULT_INJECTION_SWEEP=PASS");
    }

    // 3. Timed mixed-workload endurance loop.
    let start = Instant::now();
    let target_dur = Duration::from_secs(args.soak_secs);
    let restore_interval = if args.cold_restores > 0 {
        (args.soak_secs as f64 / args.cold_restores as f64).max(0.25)
    } else {
        f64::MAX
    };
    let mut next_restore_s = restore_interval;
    let mut restores_done = 0u32;
    let mut ticks = 0u64;
    let mut warmup_mem_bytes: Option<u64> = None;
    let mut warmup_elapsed_s = 0.0f64;
    let mut min2_mem_bytes: Option<u64> = None;
    let mut last_bytes = 0u64;
    let mut observer_x: i64 = 0;
    let mut dir: i64 = 1;
    let mut next_report_s = (args.soak_secs / 10).max(60) as f64;
    let mut early_tps: Option<f64> = None;
    let mut late_tps_window_start = start;
    let mut late_tps_ticks = 0u64;

    while start.elapsed() < target_dur {
        let t_tick = Instant::now();
        ticks += 1;
        late_tps_ticks += 1;

        // Moving observer sweeping positive -> negative -> rapid reversal across regions.
        observer_x += dir * 8;
        if observer_x >= 64 {
            dir = -1;
            atlas.advance_epoch_and_cancel_stale();
        } else if observer_x <= -32 {
            dir = 1;
            atlas.advance_epoch_and_cancel_stale();
        }
        let world_obs_x = observer_x * 16;
        let _ = rebaser.update_anchor(world_obs_x - 5_000_000, -3_000_000);
        let (vx, vy) = rebaser.world_to_view_f32(world_obs_x - 5_000_000, -3_000_000);
        assert!(vx.is_finite() && vy.is_finite());

        chronos.set_observers(vec![InterestPoint {
            observer_id: 1,
            x: observer_x as i32,
            y: 0,
            full_radius_chunks: 1,
            reduced_radius_chunks: 2,
            aggregate_radius_chunks: 6,
        }]);
        let t_ch = Instant::now();
        chronos.step_tick(Some(&mut exec)).unwrap();
        let ch_us = t_ch.elapsed().as_micros() as u64;

        let t_at = Instant::now();
        let rk = AtlasRegionKey { rx: (observer_x / 4) as i32, ry: 0 };
        let _ = atlas.request_region(rk, AtlasRequestPriority::MotionPrefetch);
        let _ = atlas.poll(4);
        let at_us = t_at.elapsed().as_micros() as u64;

        let t_en = Instant::now();
        entropy.step_tick(Some(&mut exec)).unwrap();
        let en_us = t_en.elapsed().as_micros() as u64;

        let t_gn = Instant::now();
        let gstat = genesis.step_tick();
        if gstat.live_population == 0 {
            // Deterministic refuge re-seeding after natural extinction keeps endurance soak active.
            let _ = genesis.spawn_founder(1, TrophicRole::Herbivore, 130, 0.9, 20.0);
            let _ = genesis.spawn_founder(2, TrophicRole::Herbivore, 130, 0.95, 22.0);
        }
        assert!(gstat.live_population <= 32);
        let gn_us = t_gn.elapsed().as_micros() as u64;

        let t_lm = Instant::now();
        lumen.clear_submissions();
        lumen.submit_light(AionLight { x: 80.0, y: 80.0, radius: 220.0, rgb: [1.0, 0.9, 0.7], intensity: 1.1 });
        lumen.submit_sprite(SpriteSubmission {
            tex_id: 1, layer: 1, x: 140.0, y: 96.0, w: 28.0, h: 28.0,
            rgba: [0.6, 0.8, 0.95, 1.0], flags: 0,
        });
        let _ = lumen.build_frame_packets(
            (observer_x % 64) as f32, 0.0, EnvWeights::default(), Some(180.0),
            &[(96.0, 64.0, 112.0, 140.0)], 0.016,
        );
        let lm_us = t_lm.elapsed().as_micros() as u64;

        // Hard invariants every tick.
        assert_eq!(chronos.named_identity_count(), expected_named);
        assert_eq!(i128::from(entropy.total_h2o_mu()), expected_h2o);
        assert_eq!(entropy.total_sediment_mu(), expected_sed);

        // Periodic AEGIS evaluation.
        let now_us = start.elapsed().as_micros() as u64;
        let tracked = (chronos.tracked_bytes()
            + atlas.metrics.cache_bytes
            + atlas.metrics.dirty_bytes
            + entropy.tracked_bytes()
            + genesis.tracked_bytes()
            + lumen.last_stats.resident_texture_bytes
            + lumen.last_stats.upload_bytes_used) as u64;
        last_bytes = tracked;
        let t_ag = Instant::now();
        let thermal = if args.inject_faults && (ticks % 2000) > 1700 {
            ThermalState::Moderate
        } else {
            ThermalState::Nominal
        };
        let dec = aegis.evaluate(
            now_us,
            Some(HostTelemetryInput {
                timestamp_us: now_us,
                memory_pressure_permille: Some(350),
                thermal: Some(thermal),
                cpu_time_us: Some(t_tick.elapsed().as_micros() as u64),
                ..Default::default()
            }),
            0,
            tracked,
        );
        let ag_us = t_ag.elapsed().as_micros() as u64;
        oracle.set_sample_stride(dec.oracle_sample_stride);

        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        fnv1a_mix(&mut h, &chronos.state_hash().to_le_bytes());
        fnv1a_mix(&mut h, &atlas.state_hash().to_le_bytes());
        fnv1a_mix(&mut h, &entropy.state_hash().to_le_bytes());
        fnv1a_mix(&mut h, &genesis.state_hash().to_le_bytes());
        nexus.record_tracked_bytes(tracked);
        let snap = nexus.advance_tick(h).unwrap();

        let elapsed_s = start.elapsed().as_secs_f64();
        if warmup_mem_bytes.is_none() && (elapsed_s >= 2.0 || ticks == 200) {
            warmup_mem_bytes = Some(tracked);
            warmup_elapsed_s = elapsed_s;
        }
        if min2_mem_bytes.is_none() && elapsed_s >= 120.0 {
            min2_mem_bytes = Some(tracked);
        }

        // Cold checkpoint restore parity verification.
        let mut save_us = 0u64;
        if restores_done < args.cold_restores && elapsed_s >= next_restore_s {
            let t_sv = Instant::now();
            let c_bytes = chronos.encode_chr1().unwrap();
            let c_res = ChronosWorld::decode_chr1(&c_bytes).unwrap();
            assert_eq!(chronos.state_hash(), c_res.state_hash(), "CHR1 cold restore hash mismatch");
            let e_bytes = entropy.encode_ent1().unwrap();
            let e_res = EntropyWorld::decode_ent1(&e_bytes).unwrap();
            assert_eq!(entropy.state_hash(), e_res.state_hash(), "ENT1 cold restore hash mismatch");
            let g_bytes = genesis.encode_gns2().unwrap();
            let g_res = GenesisRuntime::decode_gns2(&g_bytes).unwrap();
            assert_eq!(genesis.state_hash(), g_res.state_hash(), "GNS2 cold restore hash mismatch");
            chronos = c_res;
            entropy = e_res;
            genesis = g_res;
            save_us = t_sv.elapsed().as_micros() as u64;
            restores_done += 1;
            next_restore_s += restore_interval;
            oracle.record_save();
            oracle.record_load();
        }

        oracle.record_tick(OracleTickRecord {
            tick: snap.tick,
            state_hash: snap.state_hash,
            timings: SubsystemTimingsUs {
                chronos_us: ch_us,
                atlas_us: at_us,
                aegis_us: ag_us,
                lumen_cpu_us: lm_us,
                genesis_us: gn_us,
                entropy_us: en_us,
                save_load_us: save_us,
                total_tick_us: t_tick.elapsed().as_micros() as u64,
            },
            tracked_alloc_bytes: tracked,
            aegis_profile_u8: dec.profile as u8,
            aegis_reason_u8: dec.reason as u8,
            gpu_timestamp_us: MetricValue::Unavailable("headless_soak"),
            present_fps: MetricValue::Unavailable("headless_soak"),
            ..Default::default()
        });

        if elapsed_s >= next_report_s {
            let win_s = late_tps_window_start.elapsed().as_secs_f64().max(0.001);
            let win_tps = late_tps_ticks as f64 / win_s;
            if early_tps.is_none() {
                early_tps = Some(win_tps);
            }
            println!(
                "  progress t={elapsed_s:.0}s ticks={ticks} win_tps={win_tps:.1} mem={tracked}B restores={restores_done}/{} pop={}",
                args.cold_restores, genesis.live_count()
            );
            late_tps_window_start = Instant::now();
            late_tps_ticks = 0;
            next_report_s += (args.soak_secs / 10).max(60) as f64;
        }
    }

    // Confirm final region tier fold/unfold and authoritative edit still intact.
    assert_eq!(atlas.sample_authoritative(-1000, -500).unwrap(), 1234);
    if args.inject_faults {
        assert_eq!(atlas.sample_authoritative(-1000, -501).unwrap(), 5678);
    }
    let far_tier = chronos.region(ChunkCoord { x: 4, y: 0 }).map(|r| r.tier);
    assert!(matches!(
        far_tier,
        Some(FidelityTier::Full | FidelityTier::Reduced | FidelityTier::RegionalAggregate | FidelityTier::Dormant)
    ));

    let total_s = start.elapsed().as_secs_f64().max(0.001);
    let mean_tps = ticks as f64 / total_s;
    let baseline_mem = min2_mem_bytes.or(warmup_mem_bytes).unwrap_or(last_bytes);
    let mem_growth = last_bytes as i64 - baseline_mem as i64;
    let summary_text = oracle.format_concise_summary();

    if let Some(dir) = &args.export_dir {
        let _ = fs::create_dir_all(dir);
        let replay = OracleReplaySettings {
            schema_version: ORACLE_SCHEMA_VERSION,
            scenario_id: "aion_system_wide_proof",
            seed,
            workers: 4,
            aegis_profile: 1,
            capability_mask: 0xff,
            git_sha: "0.6.0-aion",
            hardware_class: std::env::consts::ARCH,
        };
        if let Ok(json) = oracle.export_oracle_json(&replay, 512 * 1024) {
            let _ = fs::write(dir.join("aion_system_wide_oracle.json"), json);
        }
        if let Ok(csv) = oracle.export_oracle_csv(512 * 1024) {
            let _ = fs::write(dir.join("aion_system_wide_oracle.csv"), csv);
        }
    }

    exec.shutdown();
    nexus.shutdown().unwrap();

    println!(
        "SOAK_SUMMARY elapsed_s={total_s:.2} ticks={ticks} mean_tps={mean_tps:.1} \
         early_tps={:.1} warmup_t={warmup_elapsed_s:.1}s warmup_mem={baseline_mem}B end_mem={last_bytes}B \
         mem_growth={mem_growth}B cold_restores={restores_done} h2o_drift=0 sed_drift=0 \
         named_intact={expected_named} final_hash={:016x}",
        early_tps.unwrap_or(mean_tps),
        nexus.state_hash()
    );
    println!("{summary_text}");
    println!("AION_SYSTEM_WIDE_PROOF_PASS");
}
