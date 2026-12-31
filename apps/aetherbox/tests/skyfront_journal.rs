//! Exercise both native weather edits through authored world and public journals.
use aetherbox::{
    journal::{Command, Journal, Receipt},
    powers::Direction,
    skyfronts::{FrontKind, FrontSpec},
    Preset, World,
};

#[test]
fn fronts_pulse_on_real_cells_and_cold_save_keeps_their_exact_route() {
    let (seed, side, preset) = (4507, 32, Preset::BoxWorld);
    let mut world = World::new(seed, preset, side).unwrap();
    let mut j = Journal::new(seed, preset, side).unwrap();
    let dry = (8..24)
        .flat_map(|y| (8..24).map(move |x| (x, y)))
        .find(|&(x, y)| {
            world.cell(x, y).is_some_and(|c| {
                c.material.is_solid()
                    && c.water_mu == 0
                    && c.ice_mu == 0
                    && c.lava_mu == 0
                    && !c.burning
            })
        })
        .unwrap();
    let wet = (0..side)
        .flat_map(|y| (0..side).map(move |x| (x, y)))
        .find(|&(x, y)| {
            world.cell(x, y).is_some_and(|c| {
                c.material.is_solid() && c.water_mu >= 80 && c.lava_mu == 0 && c.ice_mu == 0
            })
        })
        .unwrap();
    let original = world.cell(dry.0, dry.1).unwrap();
    assert_eq!(
        j.commit(
            &mut world,
            Command::Skyfront(FrontSpec {
                x: dry.0,
                y: dry.1,
                direction: Direction::East,
                kind: FrontKind::Rain,
                half_width: 0,
                steps: 3
            })
        )
        .unwrap(),
        Receipt::Skyfront(1)
    );
    assert_eq!(
        j.commit(
            &mut world,
            Command::Skyfront(FrontSpec {
                x: wet.0,
                y: wet.1,
                direction: Direction::South,
                kind: FrontKind::Snow,
                half_width: 0,
                steps: 1
            })
        )
        .unwrap(),
        Receipt::Skyfront(2)
    );
    assert_eq!(world.cell(dry.0, dry.1), Some(original));
    j.advance(&mut world).unwrap();
    assert!(world
        .skyfront_receipts()
        .any(|(t, r)| *t == 1 && r.id == 1 && r.rain_mu > 0));
    assert!(world
        .skyfront_receipts()
        .any(|(t, r)| *t == 1 && r.id == 2 && r.chilled_d10 > 0 && r.rain_mu == 0));
    assert_eq!(
        world.skyfronts().unwrap().fronts()[0].center,
        (dry.0 + 1, dry.1)
    );
    let (mut copy, mut cold) = Journal::reopen(&j.encode()).unwrap();
    for _ in 0..4 {
        assert_eq!(
            world.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
        j.advance(&mut world).unwrap();
        copy.advance(&mut cold).unwrap();
    }
    assert!(world.skyfronts().unwrap().fronts().is_empty());
    let log = aetherbox::observatory::chronicle_csv(&world, 65536).unwrap();
    assert!(log.contains("rain_front_pulse") && log.contains("snow_front_pulse"));
    assert_eq!(
        log,
        aetherbox::observatory::chronicle_csv(&cold, 65536).unwrap()
    );
}
