use aetherbox::{
    journal::{Command, Journal},
    terrain::build,
    Preset, Ruleset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;

/// Run with `cargo test --release --test watershed -- --ignored --nocapture`.
/// Measures the terrain recipe only. Does not include world or atlas creation.
#[test]
#[ignore = "host timing diagnostic, independent of device or frame timing"]
fn profile_watershed() {
    use std::{hint::black_box, time::Instant};
    for side in [32, 64, 96, 128] {
        let mut micros = Vec::with_capacity(100);
        let mut min_green = usize::MAX;
        let mut min_water = usize::MAX;
        black_box(build(0, Preset::Watershed, side));
        for seed in 1..=100 {
            let start = Instant::now();
            let map = black_box(build(seed, Preset::Watershed, side));
            micros.push(start.elapsed().as_micros());
            let green = map
                .iter()
                .filter(|p| p.water_mu == 0 && p.vegetation_mu > 180)
                .count();
            let water = map
                .iter()
                .filter(|p| p.water_mu > 0 && p.pressure_head > 0)
                .count();
            min_green = min_green.min(green);
            min_water = min_water.min(water);
        }
        micros.sort_unstable();
        println!("Watershed {side}² · 100 maps · p50 {} µs · p95 {} µs · minimum green cells {min_green} · minimum raised water cells {min_water}",micros[49],micros[94]);
        assert!(min_green > 0 && min_water > 0);
    }
}

#[test]
fn watershed_seed_hydraulics_and_habitats() {
    for side in [16, 47, 64, 96, 128, 256] {
        let n = usize::from(side);
        let map = build(9181, Preset::Watershed, side);
        assert_eq!(map.len(), n * n);
        assert_eq!(map, build(9181, Preset::Watershed, side));
        assert_ne!(map, build(9181 | (1 << 63), Preset::Watershed, side));
        for (i, p) in map.iter().enumerate() {
            assert_eq!(p.pressure_head, p.elevation_cm * 10 + p.water_mu as i32);
            assert!(p.pressure_head >= 0);
            assert!(p.vegetation_mu <= 1000 && p.soil_moisture_mu <= 1000);
            if i < n || i >= map.len() - n || i % n == 0 || i % n == n - 1 {
                assert_eq!(p.pressure_head, 0);
                assert!(p.water_mu > 0);
            }
        }
        let arable = map
            .iter()
            .filter(|p| {
                p.water_mu == 0 && p.vegetation_mu > 180 && p.material == EntropyMaterial::Soil
            })
            .count();
        assert!(arable > map.len() / 8);
        if side >= 64 {
            assert!(map.iter().any(|p| p.ice_mu > 0));
            assert!(map.iter().any(|p| p.elevation_cm >= 900));
            assert!(map.iter().any(|p| p.water_mu > 1000));
            assert!(
                map.iter()
                    .filter(|p| p.pressure_head > 0 && p.water_mu > 0)
                    .count()
                    > n / 2
            );
        }
    }
}

#[test]
fn watershed_new_index_and_cold_replay_after_river_cut() {
    let rules = Ruleset::V020;
    for (i, preset) in [
        Preset::Continents,
        Preset::Archipelago,
        Preset::Ring,
        Preset::BoxWorld,
        Preset::Wasteland,
        Preset::Custom,
        Preset::Watershed,
    ]
    .into_iter()
    .enumerate()
    {
        let j = Journal::new_with_ruleset(9181, preset, 64, rules).unwrap();
        assert_eq!(usize::from(j.encode()[14]), i);
    }
    let mut w = World::new_with_ruleset(9181, Preset::Watershed, 64, rules).unwrap();
    let mut j = Journal::new_with_ruleset(9181, Preset::Watershed, 64, rules).unwrap();
    let bank = w.cell(20, 22).unwrap();
    let river = w.cell(19, 22).unwrap();
    assert!(river.water_mu >= 200 && river.pressure_head > 0);
    assert_eq!(bank.water_mu, 0);
    assert!(bank.soil_moisture_mu > 300);
    j.commit(
        &mut w,
        Command::Terrain {
            x: 20,
            y: 22,
            tool: Tool::Lower,
        },
    )
    .unwrap();
    assert_eq!(w.cell(20, 22).unwrap().water_mu, 0);
    j.advance(&mut w).unwrap();
    assert!(w.cell(20, 22).unwrap().water_mu > 0);
    assert!(w.cell(19, 22).unwrap().water_mu < river.water_mu);
    let bytes = j.encode();
    let (mut reopened, mut cold) = Journal::reopen(&bytes).unwrap();
    assert_eq!(reopened.encode(), bytes);
    j.advance(&mut w).unwrap();
    reopened.advance(&mut cold).unwrap();
    assert_eq!(
        w.canonical_bytes().unwrap(),
        cold.canonical_bytes().unwrap()
    );
}
