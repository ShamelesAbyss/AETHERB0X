//! A bred founder is an actual native organism, not a fabricated ready adult.
//! The final Uplift is still an explicit player command.
use aetherbox::{
    bestiary::Kind,
    biome_brush::Profile,
    civilizations::Culture,
    journal::{Command, Journal, Receipt},
    Preset, World,
};
use eidolith_ethelia::blueprint::DevelopmentalStage;
use std::collections::BTreeSet;

const SIDE: u16 = 32;
const NURSERY: (u16, u16) = (10, 10);
const MATURITY_DEADLINE: u64 = 180;

fn cultivate(journal: &mut Journal, world: &mut World, sites: &[(u16, u16)]) {
    let mut district = BTreeSet::new();
    for &(x, y) in sites {
        for dy in -2..=2i16 {
            for dx in -2..=2i16 {
                let (Some(tx), Some(ty)) = (x.checked_add_signed(dx), y.checked_add_signed(dy))
                else {
                    continue;
                };
                district.insert((tx, ty));
            }
        }
    }
    for (x, y) in district {
        let Some(cell) = world.cell(x, y) else {
            continue;
        };
        // Do not alter or fake the outcome of wet, dangerous ground.
        if cell.water_mu == 0 && cell.lava_mu == 0 && cell.ice_mu == 0 && !cell.burning {
            let result = journal.commit(
                world,
                Command::Biome {
                    x,
                    y,
                    profile: Profile::CanopyHollow,
                },
            );
            assert!(matches!(result, Ok(Receipt::Biome(_))));
        }
    }
}

fn candidate(seed: u64) -> Option<(Journal, World, u64, [u64; 2])> {
    let mut world = World::new(seed, Preset::BoxWorld, SIDE).unwrap();
    let mut journal = Journal::new(seed, Preset::BoxWorld, SIDE).unwrap();
    let (x, y) = NURSERY;
    let sites = [(x, y), (x + 1, y)];
    cultivate(&mut journal, &mut world, &sites);
    let mut parents = [0; 2];
    for (i, (x, y)) in sites.into_iter().enumerate() {
        let Receipt::Spawn(id) = journal
            .commit(
                &mut world,
                Command::Spawn {
                    x,
                    y,
                    kind: Kind::LanternMycelith,
                },
            )
            .ok()?
        else {
            return None;
        };
        parents[i] = id;
    }
    let Receipt::Breed(child) = journal
        .commit(
            &mut world,
            Command::Breed {
                x,
                y: y + 1,
                parent_a: parents[0],
                parent_b: parents[1],
            },
        )
        .ok()?
    else {
        return None;
    };
    let child_unit = world.bestiary().get(child)?;
    assert_eq!(
        child_unit.organism().blueprint.stage,
        DevelopmentalStage::Hatchling
    );
    let newborn = world.canonical_bytes().unwrap();
    let birth_log = journal.encode();
    assert!(journal
        .commit(
            &mut world,
            Command::Uplift {
                id: child,
                x,
                y: y + 1
            }
        )
        .is_err());
    assert_eq!(journal.encode(), birth_log);
    assert_eq!(world.canonical_bytes().unwrap(), newborn);
    if world.bestiary().get(child)?.organism().intelligence_tier == 0 {
        return None;
    }
    while world.tick() < MATURITY_DEADLINE {
        let sites =
            [parents[0], parents[1], child].map(|id| world.bestiary().get(id).map(|a| (a.x, a.y)));
        let [Some(a), Some(b), Some(c)] = sites else {
            return None;
        };
        if world.tick() % 4 == 0 {
            cultivate(&mut journal, &mut world, &[a, b, c]);
        }
        let cell = world.cell(c.0, c.1)?;
        if world.bestiary().can_uplift(child, c.0, c.1, cell).is_ok() && cell.water_mu <= 32 {
            return Some((journal, world, child, parents));
        }
        journal.advance(&mut world).unwrap();
    }
    None
}

#[test]
fn public_bred_mycelith_matures_and_charters_its_own_town_exactly() {
    // Vary only the public seed, not agent state. The fixture searches a
    // bounded published set because recombination can express intelligence 0.
    let (mut journal, mut world, child, parents) = [501, 502, 503, 504]
        .into_iter()
        .find_map(candidate)
        .expect("four authored grove seeds contained no eligible grown child");
    let child_unit = world.bestiary().get(child).unwrap();
    let tile = (child_unit.x, child_unit.y);
    let ancestry = &child_unit.organism().blueprint.genome;
    let lineage = |id| {
        world
            .bestiary()
            .get(id)
            .unwrap()
            .organism()
            .blueprint
            .genome
            .lineage_id
    };
    assert_ne!(ancestry.lineage_id, lineage(parents[0]));
    assert_ne!(ancestry.lineage_id, lineage(parents[1]));
    assert_eq!(ancestry.parent_a, Some(lineage(parents[0])));
    assert_eq!(ancestry.parent_b, Some(lineage(parents[1])));
    assert!(world.tick() >= 120 && world.tick() <= MATURITY_DEADLINE);
    assert!(world.civilizations().towns().is_empty());
    let living = world.bestiary().encode();
    let Receipt::Chartered(town) = journal
        .commit(
            &mut world,
            Command::Uplift {
                id: child,
                x: tile.0,
                y: tile.1,
            },
        )
        .unwrap()
    else {
        panic!("expected an actual charter");
    };
    assert_eq!(world.bestiary().encode(), living);
    assert!(world
        .civilizations()
        .towns()
        .iter()
        .any(|t| t.id == town && t.culture == Culture::Mycelial && (t.x, t.y) == tile));
    let recorded = journal.encode();
    let (cold_j, cold) = Journal::reopen(&recorded).unwrap();
    assert_eq!(cold_j.encode(), recorded);
    assert_eq!(
        cold.canonical_bytes().unwrap(),
        world.canonical_bytes().unwrap()
    );
    assert_eq!(cold.bestiary().encode(), living);
    assert!(journal
        .commit(
            &mut world,
            Command::Uplift {
                id: child,
                x: tile.0,
                y: tile.1
            }
        )
        .is_err());
    assert_eq!(journal.encode(), recorded);
}
