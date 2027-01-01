// SPDX-License-Identifier: Apache-2.0
//! Name the party or town confirmed by this action. No pending expedition
//! counts as a settlement until a hall has actually been registered.
use crate::{
    civilizations::{worker_name, Culture},
    World,
};

fn people(world: &World, culture: Culture) -> &'static str {
    // Earlier worlds can have mixed founding bands. Name their culture only.
    if world.civilizations().dominion_law().is_none() {
        return culture.name();
    }
    match culture {
        Culture::Dawnfolk => "Dawnfolk humans",
        Culture::Verdant => "Verdant elves",
        Culture::Stonekin => "Stonekin dwarves",
        Culture::Emberborn => "Emberborn orcs",
        Culture::Rivetkin => "Rivetkin goblins",
        Culture::Mycelial => "Lantern Kin",
    }
}

pub(super) fn founded(world: &World, id: u32) -> String {
    let town = world
        .civilizations()
        .towns()
        .get(id.wrapping_sub(1) as usize);
    match (town.filter(|t| t.id == id), world.town_name(id)) {
        (Some(t), Some(name)) => format!("{} founded {name}", people(world, t.culture)),
        _ => "Settlement founded".into(),
    }
}

pub(super) fn settlers(world: &World, id: u64) -> String {
    let Some(party) = world
        .settlers()
        .and_then(|s| s.parties().iter().find(|p| p.id() == id))
    else {
        return "Settlers dispatched".into();
    };
    let (x, y) = party.tile();
    format!("{} set out from ({x}, {y})", people(world, party.culture()))
}

pub(super) fn migrant(world: &World, lease: u32, recall: bool) -> String {
    // Multiple expeditions can be active. Find the exact paid order.
    let expedition = world
        .civilizations()
        .expeditions()
        .find(|e| e.lease_id == lease);
    let Some(e) = expedition else {
        return if recall {
            "Recall requested"
        } else {
            "Expedition dispatched"
        }
        .into();
    };
    let home = world.town_name(e.town_id).unwrap_or_else(|| "home".into());
    let worker = world
        .civilizations()
        .towns()
        .get(e.town_id.wrapping_sub(1) as usize)
        .filter(|t| t.id == e.town_id)
        .map(|t| worker_name(e.worker_id, t.culture))
        .unwrap_or_else(|| "Settler".into());
    if recall {
        format!("Recall requested · {worker} back to {home}")
    } else {
        let (x, y) = e.destination;
        format!("{worker} set out from {home} for ({x}, {y})")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        journal::{Command, Journal, Receipt},
        Preset,
    };

    #[test]
    fn messages_use_the_committed_founder_without_changing_the_save() {
        let mut w = World::new_dominion(9181, Preset::Watershed, 64, false, true).unwrap();
        let mut j = Journal::new_dominion(9181, Preset::Watershed, 64, false, true).unwrap();
        let culture = Culture::Rivetkin;
        let Receipt::Found(id) = j
            .commit(
                &mut w,
                Command::Found {
                    culture,
                    x: 31,
                    y: 33,
                },
            )
            .unwrap()
        else {
            panic!()
        };
        let before = j.encode();
        let canonical = w.canonical_bytes().unwrap();
        assert_eq!(founded(&w, id), "Rivetkin goblins founded Brasswash");
        assert_eq!(before, j.encode());
        assert_eq!(canonical, w.canonical_bytes().unwrap());
        let (_, replay) = Journal::reopen(&before).unwrap();
        assert_eq!(founded(&replay, id), founded(&w, id));
        assert_eq!(people(&w, Culture::Mycelial), "Lantern Kin");
        assert_eq!(
            people(
                &World::new_frontier(9181, Preset::Watershed, 64).unwrap(),
                Culture::Verdant
            ),
            "Verdant"
        );
    }
}
