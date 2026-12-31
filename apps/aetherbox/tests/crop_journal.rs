//! Real soil, native paid food reserves and authoritative journal survival.
use aetherbox::{
    civilizations::Culture,
    crop_plots::CropEvent,
    journal::{Command, Journal, Receipt},
    Preset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;

#[test]
fn paid_native_crop_credits_once_while_burned_crop_cannot_credit() {
    let (seed, side, preset) = (4507, 32, Preset::BoxWorld);
    let mut world = World::new(seed, preset, side).unwrap();
    let mut journal = Journal::new(seed, preset, side).unwrap();
    let (x, y) = (8..24)
        .flat_map(|y| (8..24).map(move |x| (x, y)))
        .find(|&(x, y)| {
            [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
                .into_iter()
                .all(|(a, b)| {
                    world.cell(a, b).is_some_and(|c| {
                        c.material == EntropyMaterial::Soil
                            && c.water_mu == 0
                            && c.soil_moisture_mu >= 260
                            && (120..=320).contains(&c.temp_d10)
                    })
                })
        })
        .unwrap();
    assert_eq!(
        journal
            .commit(
                &mut world,
                Command::Found {
                    x,
                    y,
                    culture: Culture::Dawnfolk
                }
            )
            .unwrap(),
        Receipt::Found(1)
    );
    assert!(journal.commit(&mut world, Command::Fortify(1)).is_err());
    let Receipt::CropPlanted(id) = journal
        .commit(
            &mut world,
            Command::PlantCrop {
                town: 1,
                x: x + 1,
                y: y + 1,
            },
        )
        .unwrap()
    else {
        panic!("farm absent")
    };
    assert_eq!(world.civilizations().towns()[0].food, 16);
    let initial = journal.encode();
    let (mut cold_log, mut cold) = Journal::reopen(&initial).unwrap();
    let (mut fork_log, mut scorched) = Journal::reopen(&initial).unwrap();
    fork_log
        .commit(
            &mut scorched,
            Command::Terrain {
                x: x + 1,
                y: y + 1,
                tool: Tool::Lava,
            },
        )
        .unwrap();
    fork_log.advance(&mut scorched).unwrap();
    assert!(scorched
        .crop_receipts()
        .any(|r| r.id == id && r.event == CropEvent::Failed && r.food == 0));
    assert!(fork_log
        .commit(&mut scorched, Command::HarvestCrop(id))
        .is_err());
    let (_, scorch_replay) = Journal::reopen(&fork_log.encode()).unwrap();
    assert_eq!(
        scorch_replay.canonical_bytes().unwrap(),
        scorched.canonical_bytes().unwrap()
    );
    for _ in 0..12 {
        journal.advance(&mut world).unwrap();
        cold_log.advance(&mut cold).unwrap();
        assert_eq!(
            world.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
        if world
            .crop_receipts()
            .any(|r| r.id == id && r.event == CropEvent::Harvested)
        {
            break;
        }
        if world
            .crops()
            .unwrap()
            .plots()
            .iter()
            .any(|p| p.id() == id && p.is_mature())
        {
            let before = world.civilizations().towns()[0].food;
            let r = journal
                .commit(&mut world, Command::HarvestCrop(id))
                .unwrap();
            let Receipt::CropHarvested(r) = r else {
                panic!("no harvest receipt")
            };
            assert_eq!(world.civilizations().towns()[0].food, before + r.food);
            cold_log
                .commit(&mut cold, Command::HarvestCrop(id))
                .unwrap();
            break;
        }
    }
    let food = world.civilizations().towns()[0].food;
    assert_eq!(
        world
            .crop_receipts()
            .filter(|r| r.id == id && r.event == CropEvent::Harvested)
            .count(),
        1
    );
    assert!(journal
        .commit(&mut world, Command::HarvestCrop(id))
        .is_err());
    assert_eq!(world.civilizations().towns()[0].food, food);
    assert_eq!(
        world.canonical_bytes().unwrap(),
        cold.canonical_bytes().unwrap()
    );
}
