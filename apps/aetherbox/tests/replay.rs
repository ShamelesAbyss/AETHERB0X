use aetherbox::{replay, trial_log, Input, Preset, Tool, World, WorldError};
use eidolith::entropy::EntropyMaterial;

#[test]
fn blight_diffuses_through_the_engine_and_stresses_real_vegetation() {
    let mut infected = World::new(12, Preset::BoxWorld, 32).unwrap();
    let mut control = World::new(12, Preset::BoxWorld, 32).unwrap();
    let source = (16, 16);
    let adjacent = (17, 16);
    for world in [&mut infected, &mut control] {
        for (x, y) in [source, adjacent] {
            world
                .apply(Input {
                    tick: 0,
                    x,
                    y,
                    tool: Tool::Paint(EntropyMaterial::Soil),
                })
                .unwrap();
            assert_eq!(world.cell(x, y).unwrap().water_mu, 0);
        }
    }
    infected
        .apply(Input {
            tick: 0,
            x: source.0,
            y: source.1,
            tool: Tool::Blight,
        })
        .unwrap();
    assert_eq!(
        infected
            .cell(adjacent.0, adjacent.1)
            .unwrap()
            .influence_fields[3],
        control
            .cell(adjacent.0, adjacent.1)
            .unwrap()
            .influence_fields[3]
    );
    infected.advance().unwrap();
    control.advance().unwrap();
    let afflicted = infected.cell(source.0, source.1).unwrap();
    assert!(afflicted.vegetation_mu < control.cell(source.0, source.1).unwrap().vegetation_mu);
    assert!(
        infected
            .cell(adjacent.0, adjacent.1)
            .unwrap()
            .influence_fields[3]
            > control
                .cell(adjacent.0, adjacent.1)
                .unwrap()
                .influence_fields[3]
    );
}

#[test]
fn independent_worlds_replay_one_thousand_ticks_exactly() {
    let original = trial_log();
    let a = replay(4507, Preset::Continents, 32, 1_000, &original).unwrap();
    let b = replay(4507, Preset::Continents, 32, 1_000, &original).unwrap();
    assert_eq!(a.tick(), 1_000);
    assert_eq!(a.canonical_bytes().unwrap(), b.canonical_bytes().unwrap());
    let mut changed = original;
    changed[7].tool = Tool::Paint(EntropyMaterial::Sand);
    let other = replay(4507, Preset::Continents, 32, 1_000, &changed).unwrap();
    assert_ne!(
        a.canonical_bytes().unwrap(),
        other.canonical_bytes().unwrap()
    );
    assert_eq!(
        a.painted_material(24, 25),
        Some(EntropyMaterial::Stone as u16)
    );
    assert_eq!(other.cell(24, 25).unwrap().material, EntropyMaterial::Sand);
}

#[test]
fn invalid_inputs_are_non_mutating_and_host_budget_is_non_authoritative() {
    let mut a = World::new(12, Preset::BoxWorld, 32).unwrap();
    let before = a.canonical_bytes().unwrap();
    assert!(matches!(
        a.apply(Input {
            tick: 1,
            x: 0,
            y: 0,
            tool: Tool::Rain
        }),
        Err(WorldError::InvalidTick)
    ));
    assert!(matches!(
        a.apply(Input {
            tick: 0,
            x: 32,
            y: 0,
            tool: Tool::Rain
        }),
        Err(WorldError::OutOfBounds)
    ));
    let _ = a.presentation_budget(8_000, None);
    assert_eq!(a.canonical_bytes().unwrap(), before);
    let water0 = a.cell(2, 2).unwrap().water_mu;
    a.apply(Input {
        tick: 0,
        x: 2,
        y: 2,
        tool: Tool::Rain,
    })
    .unwrap();
    assert!(a.cell(2, 2).unwrap().water_mu > water0);
    a.advance().unwrap();
    assert_eq!(a.tick(), 1);
}
