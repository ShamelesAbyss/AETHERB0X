//! 256-square ground-only qualification: stock EIDOLITH ENTROPY/CHRONOS
//! and existing AGC1 codec, not the full app World or public save path.
use aetherbox::{
    ground_checkpoint::{decode_ground, encode_ground, GroundCheckpoint, MAX_CHECKPOINT_BYTES},
    terrain::{self, Preset},
};
use eidolith::{
    chronos::{ChronosConfig, ChronosWorld},
    entropy::{EdgePolicy, EntropyGeometry, EntropyMaterial, EntropyWorld, ENTROPY_MAX_CELLS},
};

const SIDE: u16 = 256;
const D: i32 = SIDE as i32;
const LAST: i32 = D - 1;
const SEED: u64 = 31;
const PRESETS: [Preset; 6] = [
    Preset::Continents,
    Preset::Archipelago,
    Preset::Ring,
    Preset::BoxWorld,
    Preset::Wasteland,
    Preset::Custom,
];

fn load(preset: Preset) -> GroundCheckpoint {
    let recipe = terrain::build(SEED, preset, SIDE);
    assert_eq!(recipe.len(), ENTROPY_MAX_CELLS);
    let corner = recipe[recipe.len() - 1];
    let mut surface = EntropyWorld::new(
        D,
        D,
        EntropyGeometry::TopDownPlanar,
        EdgePolicy::ClosedReflective,
        256,
    )
    .unwrap();
    for (i, cell) in recipe.into_iter().enumerate() {
        let i = i32::try_from(i).unwrap();
        surface.set_cell(i % D, i / D, cell).unwrap();
    }
    assert_eq!(surface.get_cell(LAST, LAST), Some(corner));
    assert_eq!(surface.get_cell(D, LAST), None);
    assert_eq!(surface.get_cell(LAST, D), None);
    let clock = ChronosWorld::new(ChronosConfig::standard(SEED)).unwrap();
    GroundCheckpoint { surface, clock }
}

fn step(g: &mut GroundCheckpoint) {
    g.surface.step_tick(None).unwrap();
    g.clock.step_tick(None).unwrap();
    assert_eq!(g.surface.tick(), g.clock.world_tick());
}

fn snapshot(g: &GroundCheckpoint) -> Vec<u8> {
    let bytes = encode_ground(SIDE, SEED, &g.surface, &g.clock).unwrap();
    assert_eq!(bytes.len(), MAX_CHECKPOINT_BYTES);
    bytes
}

#[test]
fn all_six_real_presets_fit_stock_native_ground_and_are_distinct() {
    let mut fingerprints = Vec::new();
    let mut dry_counts = Vec::new();
    for preset in PRESETS {
        let g = load(preset);
        let dry = (0..D)
            .flat_map(|y| (0..D).map(move |x| (x, y)))
            .filter(|&(x, y)| g.surface.get_cell(x, y).unwrap().water_mu == 0)
            .count();
        assert!(dry > 0, "{preset:?}: no dry ground");
        if preset != Preset::Wasteland {
            assert!(dry < ENTROPY_MAX_CELLS, "{preset:?}: no water");
            let ocean = g.surface.get_cell(0, 0).unwrap();
            assert!(ocean.water_mu > 0 && ocean.elevation_cm < 0);
            assert_eq!(ocean.elevation_cm * 10 + ocean.water_mu as i32, 0);
        }
        if preset == Preset::Ring {
            assert!(g.surface.get_cell(128, 128).unwrap().water_mu > 0);
            assert_eq!(g.surface.get_cell(208, 128).unwrap().water_mu, 0);
        }
        if preset == Preset::BoxWorld {
            assert_eq!(g.surface.get_cell(128, 128).unwrap().water_mu, 0);
        }
        assert_eq!(g.tick(), 0);
        let hash = g.surface.state_hash();
        assert!(!fingerprints.contains(&hash));
        fingerprints.push(hash);
        dry_counts.push(dry);
    }
    assert!(dry_counts[1] < dry_counts[0]);
    assert!(dry_counts[4] > dry_counts[3]);
}

#[test]
fn real_far_corner_edit_and_wet_native_continuation_match_cold_bytes() {
    let mut warm = load(Preset::BoxWorld);
    let mut repeat = load(Preset::BoxWorld);
    let initial = warm.surface.get_cell(LAST, LAST).unwrap();
    let wet_tile = (130, 130);
    for g in [&mut warm, &mut repeat] {
        let mut corner = initial;
        corner.material = EntropyMaterial::FirebreakStone;
        corner.durability = 619;
        g.surface.set_cell(LAST, LAST, corner).unwrap();
        let mut cell = g.surface.get_cell(wet_tile.0, wet_tile.1).unwrap();
        assert_eq!(cell.water_mu, 0);
        cell.water_mu = 2400;
        g.surface.set_cell(wet_tile.0, wet_tile.1, cell).unwrap();
        for _ in 0..2 {
            step(g);
        }
    }
    let bytes = snapshot(&warm);
    assert_eq!(snapshot(&repeat), bytes);
    drop(repeat);
    let mut cold = decode_ground(&bytes, SIDE, SEED).unwrap();
    assert_eq!(cold.tick(), 2);
    assert_eq!(snapshot(&cold), bytes);
    let corner = cold.surface.get_cell(LAST, LAST).unwrap();
    assert_eq!(corner.material, EntropyMaterial::FirebreakStone);
    assert!(
        cold.surface
            .get_cell(wet_tile.0, wet_tile.1)
            .unwrap()
            .water_mu
            < 2400
    );
    assert_eq!(
        warm.surface.get_cell(LAST, LAST),
        cold.surface.get_cell(LAST, LAST)
    );
    for _ in 0..2 {
        step(&mut warm);
        step(&mut cold);
        assert_eq!(snapshot(&warm), snapshot(&cold));
    }
    assert_eq!(cold.tick(), 4);
}
