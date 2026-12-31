//! One live public-API realm, not a private engine fixture or a device test.
use aetherbox::{
    civilizations::{Culture, FortError},
    crop_plots::CropEvent,
    journal::{Command, Journal, JournalError, Receipt},
    observatory,
    powers::{Direction, Intensity},
    settlers::ReceiptKind,
    tide_call::TideSpec,
    Preset, Tool, World, WorldError,
};
use eidolith::entropy::{EntropyCell, EntropyMaterial};

type Tile = (u16, u16);
const SIDE: u16 = 32;
const SEED: u64 = 4507;
const PRESET: Preset = Preset::BoxWorld;

fn distance((x, y): Tile, (a, b): Tile) -> u16 {
    x.abs_diff(a) + y.abs_diff(b)
}

fn scan() -> impl Iterator<Item = Tile> {
    (8..24).flat_map(|y| (8..24).map(move |x| (x, y)))
}

fn safe_soil(world: &World, (x, y): Tile) -> bool {
    world.cell(x, y).is_some_and(|c| {
        c.material == EntropyMaterial::Soil
            && c.water_mu == 0
            && c.lava_mu == 0
            && c.ice_mu == 0
            && !c.burning
            && !c.is_pillar
            && c.soil_moisture_mu >= 260
            && (120..=320).contains(&c.temp_d10)
    })
}

fn edit(journal: &mut Journal, world: &mut World, (x, y): Tile, tool: Tool) {
    assert_eq!(
        journal
            .commit(world, Command::Terrain { x, y, tool })
            .unwrap(),
        Receipt::Terrain
    );
}

fn water(world: &World) -> u64 {
    (0..SIDE)
        .flat_map(|y| (0..SIDE).map(move |x| (x, y)))
        .map(|(x, y)| world.cell(x, y).map_or(0, |c| u64::from(c.water_mu)))
        .sum()
}

fn cold_check(journal: &Journal, world: &World) -> (Journal, World) {
    let bytes = journal.encode();
    let (replay, replayed_world) = Journal::reopen(&bytes).unwrap();
    assert_eq!(replay.encode(), bytes);
    assert_eq!(
        world.canonical_bytes().unwrap(),
        replayed_world.canonical_bytes().unwrap(),
    );
    assert_eq!(
        observatory::chronicle_csv(world, 24_576).unwrap(),
        observatory::chronicle_csv(&replayed_world, 24_576).unwrap(),
    );
    (replay, replayed_world)
}

#[test]
fn paid_crop_tide_and_travelling_charter_share_one_replayable_world() {
    let mut world = World::new(SEED, PRESET, SIDE).unwrap();
    let mut log = Journal::new(SEED, PRESET, SIDE).unwrap();
    let home = scan()
        .find(|&(x, y)| {
            [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
                .into_iter()
                .all(|t| safe_soil(&world, t))
        })
        .unwrap();
    let field = (home.0 + 1, home.1 + 1);
    let start = scan()
        .find(|&(x, y)| {
            distance((x, y), home) >= 14
                && [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
                    .into_iter()
                    .all(|t| safe_soil(&world, t))
        })
        .unwrap();
    let tidal = scan()
        .find(|&(x, y)| {
            [(x, y), (x + 1, y)]
                .into_iter()
                .all(|t| distance(home, t) > 7 && distance(start, t) > 7 && safe_soil(&world, t))
                && world.cell(x + 1, y).unwrap().elevation_cm
                    <= world.cell(x, y).unwrap().elevation_cm.saturating_add(24)
        })
        .unwrap();

    assert_eq!(
        log.commit(
            &mut world,
            Command::Found {
                x: home.0,
                y: home.1,
                culture: Culture::Dawnfolk,
            },
        )
        .unwrap(),
        Receipt::Found(1),
    );
    let before_fort = world.canonical_bytes().unwrap();
    let journal_before = log.encode();
    assert!(matches!(
        log.commit(&mut world, Command::Fortify(1)),
        Err(JournalError::World(WorldError::FortRejected(
            FortError::InsufficientSupplies
        )))
    ));
    assert_eq!(world.canonical_bytes().unwrap(), before_fort);
    assert_eq!(log.encode(), journal_before);

    let initial_food = world.civilizations().towns()[0].food;
    let Receipt::CropPlanted(plot) = log
        .commit(
            &mut world,
            Command::PlantCrop {
                town: 1,
                x: field.0,
                y: field.1,
            },
        )
        .unwrap()
    else {
        panic!("no paid crop receipt")
    };
    assert_eq!(world.civilizations().towns()[0].food, initial_food - 2);
    let Receipt::Settlers(party) = log
        .commit(
            &mut world,
            Command::SendSettlers {
                x: start.0,
                y: start.1,
                culture: Culture::Verdant,
            },
        )
        .unwrap()
    else {
        panic!("no charter receipt")
    };
    assert_eq!(world.civilizations().towns().len(), 1);

    edit(&mut log, &mut world, tidal, Tool::Rain);
    let old_water = water(&world);
    let edge = (tidal.0 + 1, tidal.1);
    let before_source = world.cell(tidal.0, tidal.1).unwrap();
    let before_target = world.cell(edge.0, edge.1).unwrap();
    let Receipt::Tide(tide) = log
        .commit(
            &mut world,
            Command::Tide(TideSpec {
                x: tidal.0,
                y: tidal.1,
                direction: Direction::East,
                half_width: 0,
                reach: 1,
                intensity: Intensity::Steady,
            }),
        )
        .unwrap()
    else {
        panic!("no tide receipt")
    };
    assert_eq!(
        (tide.moved_mu, tide.changed_tiles, tide.blocked_lanes),
        (240, 2, 0)
    );
    assert_eq!(water(&world), old_water);
    for ((x, y), before, expected_water) in [
        (tidal, before_source, before_source.water_mu - 240),
        (edge, before_target, before_target.water_mu + 240),
    ] {
        let after = world.cell(x, y).unwrap();
        assert_eq!(
            after,
            EntropyCell {
                water_mu: expected_water,
                pressure_head: after.pressure_head,
                ..before
            }
        );
    }

    let (mut hazard_log, mut hazard) = cold_check(&log, &world);
    log.advance(&mut world).unwrap();
    let baseline_step = world.settlers().unwrap().parties()[0].tile();
    assert_eq!(distance(baseline_step, start), 1);
    for _ in 0..4 {
        edit(&mut hazard_log, &mut hazard, baseline_step, Tool::Raise);
    }
    edit(&mut hazard_log, &mut hazard, field, Tool::Lava);
    hazard_log.advance(&mut hazard).unwrap();
    // This fork changes the rejected hop's actual terrain, not the party.
    // The public route must choose a different adjacent passable tile.
    let changed_step = hazard.settlers().unwrap().parties()[0].tile();
    assert_eq!(distance(changed_step, start), 1);
    assert_ne!(changed_step, baseline_step);
    assert!(hazard
        .crop_receipts()
        .any(|r| r.id == plot && r.event == CropEvent::Failed && r.food == 0));
    assert!(hazard_log
        .commit(&mut hazard, Command::HarvestCrop(plot))
        .is_err());
    cold_check(&hazard_log, &hazard);

    let mut previous = baseline_step;
    for _ in 1..16 {
        log.advance(&mut world).unwrap();
        if let Some(active) = world.settlers().unwrap().parties().first() {
            if active.tile() != previous {
                assert_eq!(distance(active.tile(), previous), 1);
                previous = active.tile();
            }
        }
        let matured = world
            .crops()
            .unwrap()
            .plots()
            .iter()
            .any(|p| p.id() == plot && p.is_mature());
        if matured {
            let before = world.civilizations().towns()[0].food;
            let Receipt::CropHarvested(r) =
                log.commit(&mut world, Command::HarvestCrop(plot)).unwrap()
            else {
                panic!("no mature harvest receipt")
            };
            assert_eq!(world.civilizations().towns()[0].food, before + r.food);
        }
        if world.civilizations().towns().len() == 2
            && world
                .crop_receipts()
                .any(|r| r.id == plot && r.event == CropEvent::Harvested)
        {
            break;
        }
    }
    assert_eq!(world.civilizations().towns()[1].culture, Culture::Verdant);
    assert!(world
        .settler_receipts()
        .any(|(r, city)| r.id == party && r.kind == ReceiptKind::Registered && *city == Some(2)));
    assert_eq!(
        world
            .crop_receipts()
            .filter(|r| r.id == plot && r.event == CropEvent::Harvested && r.food > 0)
            .count(),
        1
    );
    let export = observatory::chronicle_csv(&world, 24_576).unwrap();
    assert!(export.starts_with("tick,source,kind,receipt\n"));
    assert!(export.contains("charter_registered") && export.contains("crop_harvested"));
    assert!(observatory::chronicle_csv(&hazard, 24_576)
        .unwrap()
        .contains("crop_failed"));
    let (mut cold_log, mut cold) = cold_check(&log, &world);
    log.advance(&mut world).unwrap();
    cold_log.advance(&mut cold).unwrap();
    assert_eq!(log.encode(), cold_log.encode());
    assert_eq!(
        world.canonical_bytes().unwrap(),
        cold.canonical_bytes().unwrap()
    );
}
