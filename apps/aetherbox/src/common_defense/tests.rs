// SPDX-License-Identifier: Apache-2.0
//! Deterministic fixtures enter the world through ordinary journal commands.
use super::*;
use crate::{
    civilizations::{Cargo, Culture, VoyagePurpose},
    journal::Receipt,
    Preset, Ruleset, Tool,
};
use eidolith::entropy::EntropyMaterial;

fn frontier() -> (World, Journal) {
    (
        World::new_frontier(9181, Preset::Watershed, 64).unwrap(),
        Journal::new_frontier(9181, Preset::Watershed, 64).unwrap(),
    )
}

fn four_towns() -> (World, Journal) {
    let (mut w, mut j) = frontier();
    for (culture, x, y) in [
        (Culture::Verdant, 31, 33),
        (Culture::Stonekin, 34, 29),
        (Culture::Emberborn, 28, 29),
        (Culture::Dawnfolk, 33, 23),
    ] {
        j.commit(&mut w, Command::Found { culture, x, y }).unwrap();
    }
    (w, j)
}

fn advance(w: &mut World, j: &mut Journal, until: u64) {
    while w.tick() < until {
        j.advance(w).unwrap();
    }
    assert_eq!(j.tick(), until);
}

fn summon(w: &mut World, j: &mut Journal, x: u16, y: u16) -> u32 {
    let Receipt::Summoned(id) = j
        .commit(
            w,
            Command::Summon {
                kind: CalamityKind::Cindercoil,
                x,
                y,
            },
        )
        .unwrap()
    else {
        panic!("missing summon receipt")
    };
    j.commit(w, Command::DriveCalamity { id, dx: 0, dy: 0 })
        .unwrap();
    id
}

fn silent(w: &mut World, j: &mut Journal) {
    let before = w.canonical_bytes().unwrap();
    let bytes = j.encode();
    let parts = j.rolling_parts();
    assert_eq!(respond(w, j), None);
    assert!(before == w.canonical_bytes().unwrap());
    assert!(bytes == j.encode());
    assert!(parts == j.rolling_parts());
}

fn identical(w: &World, other: &World) {
    assert_eq!(w.tick(), other.tick());
    assert_eq!(
        w.civilizations().state_hash(),
        other.civilizations().state_hash()
    );
    assert_eq!(w.calamities().state_hash(), other.calamities().state_hash());
    assert!(w.canonical_bytes().unwrap() == other.canonical_bytes().unwrap());
}

fn replay(w: &World, j: &Journal) -> (Journal, World) {
    let bytes = j.encode();
    let (copy, other) = Journal::reopen(&bytes).unwrap();
    assert!(bytes == copy.encode());
    identical(w, &other);
    (copy, other)
}

fn private(w: &World, j: &Journal) -> (Journal, World) {
    let frame = j.encode_rolling().unwrap();
    assert!(j.encode().is_empty());
    assert!(Journal::reopen(&frame).is_err());
    assert!(Journal::reopen_rolling(&frame, |_| false).is_err());
    let (copy, other) = Journal::reopen_rolling(&frame, |bytes| bytes == frame).unwrap();
    assert!(copy.encode_rolling().unwrap() == frame);
    identical(w, &other);
    (copy, other)
}

#[test]
fn rival_leaders_call_a_truce_then_fund_defense_and_ally_under_fire() {
    let (mut w, mut j) = four_towns();
    advance(&mut w, &mut j, 164);
    let id = summon(&mut w, &mut j, 31, 33);
    // Replay a world that did not subscribe. No response is inserted by a decoder.
    let (_, before) = replay(&w, &j);
    assert_eq!(before.civilizations().relation(1, 3), Some(Relation::War));
    let rolling = j.new_rolling_copy(&w).unwrap();
    let (mut owner, mut shadow) = private(&w, &rolling);

    let truce = respond(&mut w, &mut j).unwrap();
    assert_eq!(truce.decision, Decision::Truce { a: 1, b: 3 });
    assert_eq!(truce.boss, id);
    assert_eq!(Some(truce), respond(&mut shadow, &mut owner));
    assert!(truce.describe(&w).contains(&w.town_name(1).unwrap()));
    assert!(truce
        .describe(&w)
        .contains(CalamityKind::Cindercoil.label()));
    let c = w.civilizations();
    assert_eq!(c.accord(1, 3), Some(Accord::Truce { until_tick: 228 }));
    assert_eq!(c.relation(1, 3), Some(Relation::Neutral));
    assert_eq!(c.relation(2, 4), Some(Relation::War));
    identical(&w, &shadow);
    // Same tick after a cold reopen. Neither host may pay for an extra action.
    let (mut owner, mut shadow) = private(&shadow, &owner);
    silent(&mut shadow, &mut owner);
    silent(&mut w, &mut j);

    for (world, journal) in [(&mut w, &mut j), (&mut shadow, &mut owner)] {
        for tick in [168, 172, 176] {
            advance(world, journal, tick);
            silent(world, journal);
        }
        advance(world, journal, 180);
        let store = world.civilizations().towns()[0];
        assert_eq!(
            respond(world, journal).unwrap().decision,
            Decision::Fortify { town: 1 }
        );
        let after = world.civilizations().towns()[0];
        assert_eq!(after.wood, store.wood - FORT_WOOD_COST);
        assert_eq!(after.stone, store.stone - FORT_STONE_COST);
        assert!(world.civilizations().is_fortified(1));
        silent(world, journal);
        advance(world, journal, 196);
        let salvo = journal
            .commit(world, Command::CalamityBurst { id, dx: 1, dy: 0 })
            .unwrap();
        assert!(matches!(salvo, Receipt::CalamityBurst(3)));
        assert_eq!(
            respond(world, journal).unwrap().decision,
            Decision::Alliance { a: 1, b: 3 }
        );
        assert_eq!(world.civilizations().accord(1, 3), Some(Accord::Alliance));
        silent(world, journal);
        advance(world, journal, 197);
    }
    identical(&w, &shadow);
    assert!(owner.rolling_parts().unwrap().0 != rolling.rolling_parts().unwrap().0);
    replay(&w, &j);
    private(&shadow, &owner);
}

fn ally(w: &mut World, j: &mut Journal) {
    j.commit(
        w,
        Command::Decree {
            a: 1,
            b: 2,
            kind: Decree::Alliance,
        },
    )
    .unwrap();
}

#[test]
fn barter_needs_a_real_exchange_before_stone_can_return() {
    let (mut w, mut j) = four_towns();
    ally(&mut w, &mut j);
    advance(&mut w, &mut j, 36);
    summon(&mut w, &mut j, 34, 29);
    assert_eq!(
        respond(&mut w, &mut j).unwrap().decision,
        Decision::Fortify { town: 1 }
    );
    advance(&mut w, &mut j, 52);
    let before = w.civilizations().towns()[2];
    assert_eq!(
        respond(&mut w, &mut j).unwrap().decision,
        Decision::Barter {
            origin: 3,
            destination: 1
        }
    );
    let c = w.civilizations();
    let after = c.towns()[2];
    let cart = c
        .caravans()
        .iter()
        .find(|c| c.origin == 3 && c.destination == 1)
        .unwrap();
    assert_eq!(cart.cargo, Cargo::Timber);
    assert_eq!(after.wood, before.wood - cart.parcel());
    assert_eq!(after.food, before.food - 2);
    assert_eq!(after.stone, before.stone);
    let (id, crew) = (cart.id, cart.crew);
    silent(&mut w, &mut j);
    for tick in [68, 84] {
        advance(&mut w, &mut j, tick);
        silent(&mut w, &mut j);
    }
    let actual: Vec<_> = w
        .civilizations()
        .caravan_events()
        .filter(|e| e.id == id)
        .map(|e| (e.tick, e.kind, e.cargo, e.units, e.crew))
        .collect();
    assert_eq!(
        actual,
        [
            (52, CaravanEventKind::Launched, Cargo::Timber, 2, crew),
            (59, CaravanEventKind::Exchanged, Cargo::Stone, 2, crew),
            (66, CaravanEventKind::Returned, Cargo::Stone, 2, crew),
        ]
    );
    replay(&w, &j);
}

#[test]
fn relief_waits_for_a_crew_then_delivers_real_food_and_returns_the_passenger() {
    let (mut w, mut j) = frontier();
    // A hungry neighbor on deliberately poor soil, separated by a cut channel.
    for y in 25..=41 {
        for x in 36..=52 {
            j.commit(
                &mut w,
                Command::Terrain {
                    x,
                    y,
                    tool: Tool::Paint(EntropyMaterial::Sand),
                },
            )
            .unwrap();
        }
    }
    for (culture, x) in [(Culture::Verdant, 31), (Culture::Stonekin, 44)] {
        j.commit(&mut w, Command::Found { culture, x, y: 33 })
            .unwrap();
    }
    ally(&mut w, &mut j);
    for tick in [20, 36] {
        advance(&mut w, &mut j, tick);
        if tick == 20 {
            summon(&mut w, &mut j, 44, 33);
        }
        silent(&mut w, &mut j);
        for x in 32..44 {
            for _ in 0..6 {
                j.commit(
                    &mut w,
                    Command::Terrain {
                        x,
                        y: 33,
                        tool: Tool::Lower,
                    },
                )
                .unwrap();
            }
            j.commit(
                &mut w,
                Command::Terrain {
                    x,
                    y: 33,
                    tool: Tool::Rain,
                },
            )
            .unwrap();
        }
    }
    advance(&mut w, &mut j, 52);
    let before = w.civilizations().towns()[0];
    let recipient = w.civilizations().towns()[1];
    let passenger = w
        .voyage_preview(1, 2, VoyagePurpose::Supply)
        .passenger
        .unwrap();
    let aid = respond(&mut w, &mut j).unwrap();
    assert_eq!(
        aid.decision,
        Decision::Supply {
            origin: 1,
            destination: 2
        }
    );
    let after = w.civilizations().towns()[0];
    assert_eq!(after.food, before.food - VOYAGE_FOOD - SUPPLY_FOOD);
    assert_eq!(after.wood, before.wood - VOYAGE_WOOD);
    assert_eq!(w.civilizations().towns()[1].food, recipient.food);
    silent(&mut w, &mut j);
    let (mut copy, mut other) = replay(&w, &j);
    advance(&mut w, &mut j, 78);
    advance(&mut other, &mut copy, 78);
    identical(&w, &other);
    let events: Vec<_> = w
        .civilizations()
        .maritime_events()
        .filter(|e| e.purpose == VoyagePurpose::Supply && e.origin == 1 && e.destination == 2)
        .map(|e| (e.tick, e.kind, e.cargo_food, e.passenger))
        .collect();
    assert_eq!(
        events,
        [
            (52, MaritimeKind::Launched, SUPPLY_FOOD, passenger),
            (65, MaritimeKind::Delivered, SUPPLY_FOOD, passenger),
            (78, MaritimeKind::Returned, 0, passenger)
        ]
    );
}

#[test]
fn peaceful_and_legacy_worlds_are_unchanged_even_with_a_living_threat() {
    for (mut w, mut j) in [
        (
            World::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap(),
            Journal::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap(),
        ),
        (
            World::new_with_ruleset(9181, Preset::Watershed, 64, Ruleset::V020).unwrap(),
            Journal::new_with_ruleset(9181, Preset::Watershed, 64, Ruleset::V020).unwrap(),
        ),
    ] {
        j.commit(
            &mut w,
            Command::Found {
                culture: Culture::Verdant,
                x: 31,
                y: 33,
            },
        )
        .unwrap();
        advance(&mut w, &mut j, 36);
        summon(&mut w, &mut j, 31, 33);
        silent(&mut w, &mut j);
        replay(&w, &j);
    }
}

#[test]
fn quiet_distant_and_already_defeated_threats_do_not_trigger_votes() {
    let (mut w, mut j) = four_towns();
    advance(&mut w, &mut j, 36);
    silent(&mut w, &mut j);
    // Choose a legal anchor well away from every hall.
    summon(&mut w, &mut j, 13, 13);
    silent(&mut w, &mut j);
    let id = summon(&mut w, &mut j, 34, 29);
    assert!(proposals(&w).iter().any(|r| r.boss == id));
    for _ in 0..16 {
        let boss = &w
            .calamities()
            .encounters()
            .iter()
            .find(|e| e.boss.id == id)
            .unwrap()
            .boss;
        if boss.action_state == BossActionState::Defeated {
            break;
        }
        let hit = boss
            .parts
            .iter()
            .filter(|p| !p.broken)
            .min_by_key(|p| p.id != 2)
            .unwrap();
        let (x, y) = (hit.world_x.floor() as u16, hit.world_y.floor() as u16);
        j.commit(&mut w, Command::Ward { id, x, y }).unwrap();
        j.advance(&mut w).unwrap();
    }
    assert!(w
        .calamities()
        .encounters()
        .iter()
        .any(|e| e.boss.id == id && e.boss.action_state == BossActionState::Defeated));
    advance(&mut w, &mut j, 52);
    assert!(proposals(&w).is_empty());
    silent(&mut w, &mut j);
}

#[test]
fn a_new_monster_cannot_turn_an_old_truce_into_an_alliance() {
    let (mut w, mut j) = four_towns();
    j.commit(
        &mut w,
        Command::Decree {
            a: 1,
            b: 3,
            kind: Decree::Truce,
        },
    )
    .unwrap();
    advance(&mut w, &mut j, 36);
    let id = summon(&mut w, &mut j, 34, 29);
    j.commit(&mut w, Command::CalamityBurst { id, dx: 1, dy: 0 })
        .unwrap();
    assert_eq!(
        w.civilizations().accord(1, 3),
        Some(Accord::Truce {
            until_tick: TRUCE_TICKS
        })
    );
    assert!(!sustained(&w, id, TRUCE_TICKS));
    assert!(!proposals(&w)
        .iter()
        .any(|r| matches!(r.decision, Decision::Alliance { .. })));
}

#[test]
fn mismatched_session_cannot_commit_a_valid_proposal() {
    let (mut w, mut j) = four_towns();
    advance(&mut w, &mut j, 36);
    summon(&mut w, &mut j, 34, 29);
    assert!(!proposals(&w).is_empty());
    let mut foreign = Journal::new_frontier(8119, Preset::Watershed, 64).unwrap();
    let mut other = World::new_frontier(8119, Preset::Watershed, 64).unwrap();
    advance(&mut other, &mut foreign, 36);
    silent(&mut w, &mut foreign);
    assert!(respond(&mut w, &mut j).is_some());
}
