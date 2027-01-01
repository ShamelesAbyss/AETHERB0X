// SPDX-License-Identifier: Apache-2.0
//! Everbloom is a founding story on a peaceful Watershed. The simulation
//! owns every living thing. Saves replay the actions, never this generator.
use super::{Command, Journal, Receipt, World};
use aetherbox::{
    bestiary::Kind,
    biome_brush::{self, Profile},
    civilizations::{Culture, Decree},
    exotics::Recipe,
    powers::Age,
};

type Tile = (u16, u16);

fn distance((x, y): Tile, (u, v): Tile) -> u16 {
    x.abs_diff(u) + y.abs_diff(v)
}

fn ring((x, y): Tile) -> [Tile; 4] {
    [(x, y - 1), (x + 1, y), (x, y + 1), (x - 1, y)]
}

// Look for fertile pockets near water. Keep stone for the builders and
// leave the watershed, ice and shoreline intact. Nearby towns can meet.
fn sites(world: &World) -> Vec<Tile> {
    let side = world.side();
    let center = (side / 2, side / 2);
    let mut candidates = Vec::new();
    for y in 2..side - 2 {
        for x in 2..side - 2 {
            let tile = (x, y);
            let Some(c) = world.cell(x, y) else { continue };
            if c.water_mu != 0 || c.ice_mu != 0 || c.vegetation_mu < 100 {
                continue;
            }
            if !ring(tile).into_iter().all(|(i, j)| {
                world.cell(i, j).is_some_and(|n| {
                    !n.material.is_foundation()
                        && biome_brush::transform(Profile::WhisperGlade, n).is_ok()
                })
            }) {
                continue;
            }
            let mut score = i32::from(c.vegetation_mu / 60) - i32::from(distance(tile, center));
            for j in y - 2..=y + 2 {
                for i in x - 2..=x + 2 {
                    if let Some(n) = world.cell(i, j) {
                        score += if n.water_mu >= 100 {
                            3
                        } else if n.vegetation_mu >= 200 {
                            2
                        } else {
                            0
                        };
                    }
                }
            }
            candidates.push((score, tile));
        }
    }
    let mut homes = Vec::new();
    for _ in Culture::ALL {
        let best = candidates
            .iter()
            .filter_map(|&(score, tile)| {
                let gap = homes.iter().map(|&p| distance(p, tile)).min().unwrap_or(8);
                (gap >= 7).then_some((score - 6 * i32::from(gap.abs_diff(8)), tile))
            })
            .max();
        let Some((_, tile)) = best else { break };
        homes.push(tile);
    }
    homes
}

// Grow a woodland around the village. Each council
// pays for seed from its own stores and assigns one of its real workers.
fn garden(world: &mut World, journal: &mut Journal, home: Tile, town: u32) -> Option<()> {
    // Extend damp glades into thin ground along a woodland edge.
    // Preserve the river, healthy trees and any nearby exposed rock.
    for y in home.1 - 2..=home.1 + 2 {
        for x in home.0 - 2..=home.0 + 2 {
            let cell = world.cell(x, y)?;
            if distance(home, (x, y)) < 2
                || cell.material.is_foundation()
                || cell.vegetation_mu >= 460
            {
                continue;
            }
            let profile = if cell.soil_moisture_mu < 230 {
                Profile::WhisperGlade
            } else {
                Profile::CanopyHollow
            };
            if biome_brush::transform(profile, cell).is_ok() {
                let Receipt::Biome(true) = journal
                    .commit(world, Command::Biome { x, y, profile })
                    .ok()?
                else {
                    return None;
                };
            }
        }
    }
    let mut tiles = ring(home);
    tiles.rotate_left(((world.seed() ^ u64::from(town)) & 3) as usize);
    let profiles = [
        Profile::WhisperGlade,
        Profile::CanopyHollow,
        Profile::SedgeMire,
        Profile::WhisperGlade,
    ];
    for ((x, y), profile) in tiles.into_iter().zip(profiles) {
        let Receipt::Biome(_) = journal
            .commit(world, Command::Biome { x, y, profile })
            .ok()?
        else {
            return None;
        };
    }
    let [(x, y), canopy, mire, glade] = tiles;
    let Receipt::CropPlanted(plot) = journal
        .commit(world, Command::PlantCrop { town, x, y })
        .ok()?
    else {
        return None;
    };
    let Receipt::FarmhandAssigned {
        town: origin,
        order,
    } = journal.commit(world, Command::AssignFarmhand(plot)).ok()?
    else {
        return None;
    };
    if town != origin || order.plot != plot {
        return None;
    }
    let (x, y) = glade;
    let Receipt::Spawn(_) = journal
        .commit(
            world,
            Command::Spawn {
                x,
                y,
                kind: Kind::VerdantStag,
            },
        )
        .ok()?
    else {
        return None;
    };
    for ((x, y), recipe) in [(canopy, Recipe::CanopySkimmer), (mire, Recipe::MireJelly)] {
        let Receipt::ExoticSpawned(_) = journal
            .commit(world, Command::SpawnExotic { x, y, recipe })
            .ok()?
        else {
            return None;
        };
    }
    Some(())
}

fn wanderers(world: &mut World, journal: &mut Journal) {
    // The rare highland bird needs an actual summit. Do not level the
    // landscape to force a complete collection on every seed.
    let mut visitors = [
        (Recipe::Suncrest, 1),
        (Recipe::AbyssLantern, 3),
        (Recipe::QuartzSerpent, 2),
    ];
    let mut natives = [
        (Kind::CrystalGrazer, 4),
        (Kind::AbyssShoal, 9),
        (Kind::LanternMycelith, 6),
        (Kind::VerdantStag, 4),
        (Kind::AetherDrift, 4),
    ];
    let side = u32::from(world.side());
    let area = side * side;
    let start = world.seed() as u32 % area;
    // 293 is coprime to all supported areas, including 96².
    for n in 0..area {
        let index = (start + n * 293) % area;
        let (x, y) = ((index % side) as u16, (index / side) as u16);
        let Some(cell) = world.cell(x, y) else {
            continue;
        };
        if world.civilizations().owner_at(x, y).is_some() {
            continue;
        }
        if let Some((recipe, left)) = visitors
            .iter_mut()
            .find(|(r, left)| *left > 0 && r.admits(cell))
        {
            if matches!(
                journal.commit(
                    world,
                    Command::SpawnExotic {
                        x,
                        y,
                        recipe: *recipe
                    }
                ),
                Ok(Receipt::ExoticSpawned(_))
            ) {
                *left -= 1;
            }
        } else if let Some((kind, left)) = natives
            .iter_mut()
            .find(|(k, left)| *left > 0 && k.suitable(cell))
        {
            if matches!(
                journal.commit(world, Command::Spawn { x, y, kind: *kind }),
                Ok(Receipt::Spawn(_))
            ) {
                *left -= 1;
            }
        }
        if visitors.iter().all(|v| v.1 == 0) && natives.iter().all(|v| v.1 == 0) {
            break;
        }
    }
}

/// Called only on a fresh, unpublished Android host candidate. A failed
/// starter must be discarded before the active game or slot is replaced.
pub(super) fn settle(world: &mut World, journal: &mut Journal) -> bool {
    if world.tick() != 0
        || !world.is_frontier()
        || !world.civic_expansion()
        || !world.civilizations().peaceful()
        || !world.civilizations().towns().is_empty()
    {
        return false;
    }
    let homes = sites(world);
    if homes.len() < 2
        || !matches!(
            journal.commit(world, Command::Age(Age::Seedtide)),
            Ok(Receipt::Age(true))
        )
    {
        return false;
    }
    let mut previous = None;
    let cultures = [
        Culture::Verdant,
        Culture::Dawnfolk,
        Culture::Stonekin,
        Culture::Emberborn,
    ];
    for ((x, y), culture) in homes.into_iter().zip(cultures) {
        let Ok(Receipt::Found(town)) = journal.commit(world, Command::Found { x, y, culture })
        else {
            return false;
        };
        if garden(world, journal, (x, y), town).is_none() {
            return false;
        }
        if let Some(a) = previous {
            if !matches!(
                journal.commit(
                    world,
                    Command::Decree {
                        a,
                        b: town,
                        kind: Decree::Alliance
                    }
                ),
                Ok(Receipt::Decreed)
            ) {
                return false;
            }
        }
        previous = Some(town);
    }
    wanderers(world, journal);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use aetherbox::{
        civilizations::{Accord, Relation},
        crop_plots::CropEvent,
        Preset,
    };

    fn start(seed: u64, side: u16) -> (Journal, World) {
        let mut world = World::new_peaceful_frontier(seed, Preset::Watershed, side).unwrap();
        let mut journal = Journal::new_peaceful_frontier(seed, Preset::Watershed, side).unwrap();
        assert!(settle(&mut world, &mut journal));
        (journal, world)
    }

    fn peaceful(world: &World) {
        let civ = world.civilizations();
        assert!(world.civic_expansion() && civ.peaceful());
        assert!(civ.campaigns().is_empty());
        assert_eq!(civ.campaign_counts(), (0, 0));
        for a in civ.towns() {
            for b in civ.towns().iter().filter(|b| b.id > a.id) {
                assert_ne!(civ.relation(a.id, b.id), Some(Relation::War));
            }
        }
    }

    #[test]
    fn gardens_and_farmers_are_paid_for_and_replay_at_every_size() {
        for (seed, side) in [(0, 64), (1, 96), (4507, 128), (u64::MAX, 256)] {
            let (journal, world) = start(seed, side);
            peaceful(&world);
            assert_eq!(world.age(), Age::Seedtide);
            let civ = world.civilizations();
            assert_eq!((civ.towns().len(), civ.workers().len()), (4, 20));
            for t in civ.towns() {
                assert_eq!(t.food, 16);
                if t.id > 1 {
                    assert_eq!(civ.accord(t.id - 1, t.id), Some(Accord::Alliance));
                }
                let order = world.farmhand(t.id).unwrap();
                assert!(civ
                    .workers()
                    .iter()
                    .any(|w| w.town == t.id && w.id == order.worker));
                let plot = world
                    .crops()
                    .unwrap()
                    .plots()
                    .iter()
                    .find(|p| p.id() == order.plot)
                    .unwrap();
                assert_eq!(plot.town(), t.id);
                let (x, y) = plot.tile();
                let planted = world.cell(x, y).unwrap();
                assert!(planted.vegetation_mu >= 460 && planted.influence_fields[2] >= 480);
            }
            for kind in [
                Kind::AbyssShoal,
                Kind::VerdantStag,
                Kind::LanternMycelith,
                Kind::CrystalGrazer,
                Kind::AetherDrift,
            ] {
                assert!(world.bestiary().individuals().any(|a| a.kind == kind
                    && a.health > 0
                    && kind.suitable(world.cell(a.x, a.y).unwrap())));
            }
            for recipe in [
                Recipe::CanopySkimmer,
                Recipe::MireJelly,
                Recipe::AbyssLantern,
                Recipe::QuartzSerpent,
            ] {
                assert!(world
                    .exotics()
                    .unwrap()
                    .individuals()
                    .any(|a| a.recipe == recipe
                        && a.health > 0
                        && recipe.admits(world.cell(a.x, a.y).unwrap())));
            }
            let bytes = journal.encode();
            assert_eq!(&bytes[..4], b"ABJF");
            let (replay, restored) = Journal::reopen(&bytes).unwrap();
            assert_eq!(replay.encode(), bytes);
            assert!(restored.canonical_bytes().unwrap() == world.canonical_bytes().unwrap());
            peaceful(&restored);
        }
    }

    #[test]
    fn harvest_and_expansion_continue_across_portable_and_private_saves() {
        let (mut journal, mut world) = start(9181, 64);
        let before = world.bestiary().encode();
        for _ in 0..12 {
            journal.advance(&mut world).unwrap();
            peaceful(&world);
        }
        assert!(world
            .crop_receipts()
            .any(|r| r.event == CropEvent::Harvested && r.food > 0));
        assert!(world.bestiary().encode() != before);
        let original = journal.encode();
        let (mut replay, mut cold) = Journal::reopen(&original).unwrap();
        let private = journal
            .new_rolling_copy(&world)
            .unwrap()
            .encode_rolling()
            .unwrap();
        assert_eq!(journal.encode(), original);
        let (mut rolling, mut warm) = Journal::reopen_rolling(&private, |b| b == private).unwrap();
        for n in 0..=68 {
            if n > 0 {
                journal.advance(&mut world).unwrap();
                replay.advance(&mut cold).unwrap();
                rolling.advance(&mut warm).unwrap();
            }
            peaceful(&warm);
            let state = world.canonical_bytes().unwrap();
            assert!(cold.canonical_bytes().unwrap() == state);
            assert!(warm.canonical_bytes().unwrap() == state);
        }
        assert!(warm.civilizations().known_pairs() > 0);
        assert!(warm.civilizations().towns().len() > 4);
        assert!(warm.civilizations().workers().len() > 20);
        assert_eq!(journal.encode(), replay.encode());
        let frame = rolling.encode_rolling().unwrap();
        let (_, restored) = Journal::reopen_rolling(&frame, |b| b == frame).unwrap();
        assert!(restored.canonical_bytes().unwrap() == world.canonical_bytes().unwrap());
        peaceful(&restored);
    }

    #[test]
    fn ordinary_frontiers_and_established_games_are_left_alone() {
        let mut world = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
        let mut journal = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
        let before = journal.encode();
        assert!(!settle(&mut world, &mut journal));
        assert_eq!(before, journal.encode());
        let (mut journal, mut world) = start(9181, 64);
        let before = journal.encode();
        assert!(!settle(&mut world, &mut journal));
        assert_eq!(before, journal.encode());
    }
}
