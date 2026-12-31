use aetherbox::{
    journal::{Command, Journal, Receipt},
    Preset, World,
};

#[test]
fn native_mire_changes_terrain_and_replays_then_extinguishes() {
    let seed = 4507;
    let preset = Preset::BoxWorld;
    let mut world = World::new(seed, preset, 32).unwrap();
    let mut log = Journal::new(seed, preset, 32).unwrap();
    let ((x, y), old) = (6..26)
        .flat_map(|y| (6..26).map(move |x| (x, y)))
        .find_map(|(x, y)| {
            let c = world.cell(x, y)?;
            let eligible = c.material == eidolith::entropy::EntropyMaterial::Soil
                && c.durability >= 24
                && !c.burning
                && !c.is_pillar
                && !c.ceiling_connected
                && [(x, y), (x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]
                    .into_iter()
                    .all(|(a, b)| {
                        world
                            .cell(a, b)
                            .is_some_and(|n| n.water_mu == 0 && n.lava_mu == 0 && n.ice_mu == 0)
                    });
            eligible.then_some(((x, y), c))
        })
        .unwrap();
    assert_eq!(
        log.commit(&mut world, Command::Aethermire { x, y })
            .unwrap(),
        Receipt::Aethermire(72)
    );
    log.advance(&mut world).unwrap();
    assert!(world.cell(x, y).unwrap().durability < old.durability);
    let (mut replay, mut cold) = Journal::reopen(&log.encode()).unwrap();
    for _ in 0..24 {
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
        log.advance(&mut world).unwrap();
        replay.advance(&mut cold).unwrap();
    }
    assert_eq!(world.mire().cells().len(), 0);
    assert_eq!(
        cold.canonical_bytes().unwrap(),
        world.canonical_bytes().unwrap()
    );
}
