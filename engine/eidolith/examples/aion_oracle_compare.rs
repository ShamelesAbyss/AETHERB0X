//! Standalone ORACLE profiling comparison & JSON/CSV export example.
//! Run: `cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_oracle_compare`

use eidolith::nexus::{NexusEngine, NexusSettingsV1};
use eidolith::oracle::{
    compare_runs, MetricValue, OracleProfiler, OracleReplaySettings, OracleTickRecord,
    SubsystemTimingsUs, ORACLE_SCHEMA_VERSION,
};
use std::time::Instant;

fn run_profiled(seed: u64, stride: u32, enable_oracle: bool) -> (u64, u64, OracleProfiler) {
    let mut eng = NexusEngine::initialize(NexusSettingsV1::full_simulation(seed)).unwrap();
    let mut prof = OracleProfiler::new(enable_oracle, 256, stride).unwrap();
    let mut acc = seed ^ 0x9e37_79b9_7f4a_7c15;
    let start = Instant::now();
    for tick in 0..10_000u64 {
        let t_tick = Instant::now();
        acc = acc.wrapping_mul(6364136223846793005).wrapping_add(tick);
        let snap = eng.advance_tick(acc).unwrap();
        if enable_oracle {
            let dt = t_tick.elapsed().as_micros() as u64;
            prof.record_tick(OracleTickRecord {
                tick: snap.tick,
                state_hash: snap.state_hash,
                timings: SubsystemTimingsUs { total_tick_us: dt, ..Default::default() },
                tracked_alloc_bytes: snap.tracked_bytes,
                gpu_timestamp_us: MetricValue::Unavailable("headless_cpu_only"),
                present_fps: MetricValue::Unavailable("no_swapchain"),
                ..Default::default()
            });
        }
    }
    let wall_us = start.elapsed().as_micros() as u64;
    (eng.state_hash(), wall_us, prof)
}

fn main() {
    let (h_off, us_off, _) = run_profiled(20261226, 16, false);
    let (h_on, us_on, mut prof_sampled) = run_profiled(20261226, 16, true);
    let (h_full, _, mut prof_dense) = run_profiled(20261226, 1, true);
    assert_eq!(h_off, h_on);
    assert_eq!(h_off, h_full);

    let s_sampled = prof_sampled.summarize();
    let s_dense = prof_dense.summarize();
    let cmp = compare_runs(&s_dense, &s_sampled);
    let replay = OracleReplaySettings {
        schema_version: ORACLE_SCHEMA_VERSION,
        scenario_id: "oracle_compare_probe",
        seed: 20261226,
        workers: 1,
        aegis_profile: 1,
        capability_mask: 0xff,
        git_sha: "feat/v0.6.0-aion",
        hardware_class: "desktop_cpu",
    };
    let json = prof_sampled.export_oracle_json(&replay, 128 * 1024).unwrap();
    let csv = prof_sampled.export_oracle_csv(128 * 1024).unwrap();
    println!("=== ORACLE COMPARISON & PARITY PROBE ===");
    println!("disabled_us={us_off} sampled_us={us_on} state_hash={h_on:016x} parity=PASS");
    println!("{}", prof_sampled.format_concise_summary());
    println!(
        "compare(dense_vs_sampled): p50_delta={:+.1}% p95_delta={:+.1}% hash_match={} json_bytes={} csv_bytes={}",
        cmp.p50_delta_pct,
        cmp.p95_delta_pct,
        cmp.state_hash_match,
        json.len(),
        csv.len()
    );
}
