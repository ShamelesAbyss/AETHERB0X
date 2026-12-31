use aetherbox::{
    journal::{Command, Journal, Receipt},
    powers::{Direction, Intensity},
    tide_call::TideSpec,
    Preset, Tool, World,
};

#[test]
fn journal_tide_moves_actual_water_and_cold_replay_is_exact() {
    let preset = Preset::BoxWorld;
    let (seed, side) = (4507, 32);
    let mut world = World::new(seed, preset, side).unwrap();
    let mut journal = Journal::new(seed, preset, side).unwrap();
    let (x, y) = (4..28)
        .flat_map(|y| (4..28).map(move |x| (x, y)))
        .find(|&(x, y)| {
            let a = world.cell(x, y).unwrap();
            let b = world.cell(x + 1, y).unwrap();
            a.material.is_flammable()
                && b.material.is_flammable()
                && a.water_mu == 0
                && b.water_mu == 0
                && a.ice_mu == 0
                && b.ice_mu == 0
                && a.lava_mu == 0
                && b.lava_mu == 0
                && b.elevation_cm <= a.elevation_cm.saturating_add(24)
        })
        .unwrap();
    journal
        .commit(
            &mut world,
            Command::Terrain {
                x,
                y,
                tool: Tool::Rain,
            },
        )
        .unwrap();
    let before = world.cell(x, y).unwrap().water_mu;
    let cmd = TideSpec {
        x,
        y,
        direction: Direction::East,
        half_width: 0,
        reach: 1,
        intensity: Intensity::Steady,
    };
    let Receipt::Tide(flow) = journal.commit(&mut world, Command::Tide(cmd)).unwrap() else {
        panic!("unrecorded Tide");
    };
    assert_eq!((flow.moved_mu, flow.changed_tiles), (240, 2));
    assert_eq!(world.cell(x, y).unwrap().water_mu, before - 240);
    assert_eq!(world.cell(x + 1, y).unwrap().water_mu, 240);
    let (mut cold_log, mut cold) = Journal::reopen(&journal.encode()).unwrap();
    for _ in 0..3 {
        assert_eq!(
            world.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
        journal.advance(&mut world).unwrap();
        cold_log.advance(&mut cold).unwrap();
    }
}
