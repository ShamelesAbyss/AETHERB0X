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

type Tile = (u16, u16);

// Map north is up. Small differences on the shorter axis should not turn a
// nearly horizontal or vertical bearing into a diagonal.
fn bearing(from: Tile, to: Tile) -> Option<&'static str> {
    let dx = i32::from(to.0) - i32::from(from.0);
    let dy = i32::from(to.1) - i32::from(from.1);
    match (dx, dy) {
        (0, 0) => None,
        _ if dx.abs() > 2 * dy.abs() => Some(if dx > 0 { "east" } else { "west" }),
        _ if dy.abs() > 2 * dx.abs() => Some(if dy > 0 { "south" } else { "north" }),
        _ => Some(match (dx > 0, dy > 0) {
            (true, true) => "southeast",
            (true, false) => "northeast",
            (false, true) => "southwest",
            (false, false) => "northwest",
        }),
    }
}

fn starting_place(world: &World, tile: Tile) -> String {
    // Free parties have no sponsor. A nearby occupied hall is a landmark
    // only, even if it belongs to the same culture.
    let nearest = world
        .civilizations()
        .towns()
        .iter()
        .filter(|t| t.residents > 0)
        .min_by_key(|t| {
            let x = u64::from(t.x.abs_diff(tile.0));
            let y = u64::from(t.y.abs_diff(tile.1));
            (x * x + y * y, t.id)
        });
    if let Some(t) = nearest {
        if let Some(name) = world.town_name(t.id) {
            return match bearing((t.x, t.y), tile) {
                Some(way) => format!("{way} of {name}"),
                None => format!("at {name}"),
            };
        }
    }
    let mid = world.side() / 2;
    if tile.0.abs_diff(mid).max(tile.1.abs_diff(mid)) <= world.side() / 6 {
        return "near the center".into();
    }
    match bearing((mid, mid), tile) {
        Some(way) => format!("in the {way}"),
        None => "near the center".into(),
    }
}

pub(super) fn settlers(world: &World, id: u64) -> String {
    let Some(party) = world
        .settlers()
        .and_then(|s| s.parties().iter().find(|p| p.id() == id))
    else {
        return "Settlers dispatched".into();
    };
    let start = party
        .path()
        .first()
        .copied()
        .unwrap_or_else(|| party.tile());
    format!(
        "{} set out {}",
        people(world, party.culture()),
        starting_place(world, start)
    )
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
        match bearing(e.origin, e.destination) {
            Some(way) => format!("{worker} set out for land {way} of {home}"),
            None => format!("{worker} set out from {home}"),
        }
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
    fn landmarks_describe_the_real_departure_without_conferring_ownership() {
        let mut w = World::new_dominion(9181, Preset::Watershed, 64, false, true).unwrap();
        assert_eq!(starting_place(&w, (31, 33)), "near the center");
        assert_eq!(starting_place(&w, (60, 56)), "in the southeast");
        assert_eq!(starting_place(&w, (32, 0)), "in the north");
        let mut j = Journal::new_dominion(9181, Preset::Watershed, 64, false, true).unwrap();
        for (culture, x, y) in [
            (Culture::Verdant, 16, 19),
            (Culture::Stonekin, 48, 48),
            (Culture::Emberborn, 48, 16),
            (Culture::Dawnfolk, 16, 45),
        ] {
            j.commit(&mut w, Command::Found { culture, x, y }).unwrap();
        }
        assert_eq!(starting_place(&w, (16, 45)), "at Sunford");
        assert_eq!(starting_place(&w, (48, 28)), "south of Ashstead");
        assert_eq!(starting_place(&w, (30, 19)), "east of Willowwash");
        let send = Command::SendSettlers {
            culture: Culture::Rivetkin,
            x: 31,
            y: 33,
        };
        let Receipt::Settlers(id) = j.commit(&mut w, send).unwrap() else {
            panic!()
        };
        assert_eq!(
            settlers(&w, id),
            "Rivetkin goblins set out northeast of Sunford"
        );
        assert_eq!(w.civilizations().towns().len(), 4);
    }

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
