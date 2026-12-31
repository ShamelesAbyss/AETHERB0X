//! Real soil, native paid food reserves and authoritative journal survival.
use aetherbox::{
    civilizations::Culture,
    crop_plots::CropEvent,
    journal::{Command, Journal, Receipt},
    Preset, World,
};
use eidolith::entropy::EntropyMaterial;

#[test]
fn assigned_native_farmhand_walks_to_owned_plot_and_harvests_it() {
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
    let before = world.canonical_bytes().unwrap();
    assert!(world.assign_farmhand(u64::MAX).is_err());
    assert_eq!(before, world.canonical_bytes().unwrap());
    let (town, order) = world.assign_farmhand(id).unwrap();
    assert_eq!(town, 1);
    let p = (x + 1, y + 1);
    let mut worker_arrived = false;
    for _ in 0..12 {
        journal.advance(&mut world).unwrap();
        worker_arrived |= world
            .civilizations()
            .workers()
            .iter()
            .any(|w| w.id == order.worker && (w.x, w.y) == p);
        if world
            .crop_receipts()
            .any(|r| r.id == id && r.event == CropEvent::Harvested)
        {
            break;
        }
    }
    assert!(worker_arrived);
    assert_eq!(
        world
            .crop_receipts()
            .filter(|r| r.id == id
                && r.event == CropEvent::Harvested
                && r.town == town
                && r.food > 0)
            .count(),
        1
    );
    assert_eq!(
        world.farmhand(town),
        None,
        "removed crop invalidates its order"
    );
    assert!(matches!(
        aetherbox::staged_world_checkpoint::capture_staged_world(&world),
        Err(aetherbox::staged_world_checkpoint::StagedWorldError::UnsupportedFarmhandHistory)
    ));
}
