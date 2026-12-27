//! Multi-seed GENESIS ALife trial harness (reports ALL seeds honestly, including unfavorable outcomes).
//! Run: `cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_genesis_trials`

use eidolith::genesis_alife::{
    GenesisAdaptationMode, GenesisConfig, GenesisRuntime, HabitatState, TrophicRole,
};

fn run_trial(seed: u64, adapt: bool, mutate: bool) -> (usize, u32, f32, f32, u64, u64) {
    let mut cfg = GenesisConfig::standard(seed);
    cfg.max_population = 32;
    cfg.adaptation = if adapt {
        GenesisAdaptationMode::BoundedAdaptation {
            max_learners_per_tick: 32,
            max_edge_updates_per_tick: 128,
        }
    } else {
        GenesisAdaptationMode::FrozenModelFallback
    };
    cfg.controls.enable_training = adapt;
    cfg.controls.allow_trait_mutation = mutate;
    let mut rt = GenesisRuntime::new(cfg).unwrap();
    rt.add_habitat(HabitatState {
        habitat_id: 1,
        temp_c: 14.0,
        moisture: 0.6,
        hazard: 0.05,
        food_stock: 500,
        food_regen_per_tick: 45,
        food_cap: 900,
        carrying_capacity: 20,
        migrated_in: 0,
        migrated_out: 0,
        births: 0,
        deaths: 0,
    });
    rt.add_habitat(HabitatState {
        habitat_id: 2,
        temp_c: 24.0,
        moisture: 0.75,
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
        rt.spawn_founder(1, TrophicRole::Herbivore, 120, 0.7 + (i as f32) * 0.07, 20.0).unwrap();
    }
    rt.spawn_founder(2, TrophicRole::Omnivore, 120, 0.9, 22.0).unwrap();
    let mut last = rt.step_tick();
    for _ in 0..120 {
        last = rt.step_tick();
    }
    (
        last.live_population,
        last.max_generation,
        last.mean_forage_efficiency,
        last.mean_weight_delta_l1,
        last.births_total,
        last.migrations_total,
    )
}

fn main() {
    println!("=== GENESIS ALIFE 8-SEED TRIALS (reporting ALL outcomes honestly) ===");
    let seeds = [101u64, 202, 303, 404, 505, 606, 707, 808];
    for &(label, adapt, mutate) in &[
        ("frozen_locked", false, false),
        ("frozen_evolving", false, true),
        ("adaptive_locked", true, false),
        ("adaptive_evolving", true, true),
    ] {
        let mut sum_pop = 0usize;
        let mut sum_fe = 0.0f32;
        let mut sum_dl1 = 0.0f32;
        let mut sum_births = 0u64;
        let mut sum_mig = 0u64;
        let mut extinct = 0usize;
        for &seed in &seeds {
            let (pop, max_g, fe, dl1, births, mig) = run_trial(seed, adapt, mutate);
            if pop == 0 { extinct += 1; }
            sum_pop += pop;
            sum_fe += fe;
            sum_dl1 += dl1;
            sum_births += births;
            sum_mig += mig;
            println!("  [{label}] seed={seed} pop={pop} max_gen={max_g} fe={fe:.3} dL1={dl1:.3} births={births} migrations={mig}");
        }
        println!(
            "  SUMMARY[{label}]: mean_pop={:.1} extinct={extinct}/8 mean_fe={:.3} mean_dL1={:.3} total_births={sum_births} total_migrations={sum_mig}",
            sum_pop as f64 / 8.0,
            sum_fe / 8.0,
            sum_dl1 / 8.0
        );
    }
    println!("GENESIS_TRIALS_COMPLETE");
}
