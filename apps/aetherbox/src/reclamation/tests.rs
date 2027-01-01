// SPDX-License-Identifier: Apache-2.0
use super::*;
use crate::{
    civilizations::{Culture, Decree},
    crop_plots::CropEvent,
    journal::{JournalError, MAX_COMMANDS},
    Preset, Ruleset, Tool,
};

fn advance(w: &mut World, j: &mut Journal, until: u64) {
    while w.tick() < until {
        j.advance(w).unwrap();
    }
    assert_eq!(w.tick(), until);
}

fn breach(w: &mut World, j: &mut Journal, x: u16, y: u16) -> u32 {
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
        panic!("missing boss")
    };
    j.commit(w, Command::DriveCalamity { id, dx: 0, dy: 0 })
        .unwrap();
    id
}

fn defeat(w: &mut World, j: &mut Journal, id: u32) {
    for _ in 0..16 {
        let boss = &w
            .calamities()
            .encounters()
            .iter()
            .find(|e| e.boss.id == id)
            .unwrap()
            .boss;
        if boss.action_state == BossActionState::Defeated {
            return;
        }
        let p = boss
            .parts
            .iter()
            .filter(|p| !p.broken)
            .min_by_key(|p| p.id != 2)
            .unwrap();
        let (x, y) = (p.world_x.floor() as u16, p.world_y.floor() as u16);
        j.commit(w, Command::Ward { id, x, y }).unwrap();
        j.advance(w).unwrap();
    }
    panic!("failed to defeat Cindercoil");
}

fn island() -> (World, Journal) {
    let mut w = World::new_frontier(9181, Preset::Archipelago, 64).unwrap();
    let mut j = Journal::new_frontier(9181, Preset::Archipelago, 64).unwrap();
    j.commit(
        &mut w,
        Command::Found {
            culture: Culture::Emberborn,
            x: 28,
            y: 29,
        },
    )
    .unwrap();
    (w, j)
}

fn aftermath() -> (World, Journal) {
    let (mut w, mut j) = island();
    let id = breach(&mut w, &mut j, 28, 29);
    defeat(&mut w, &mut j, id);
    assert_eq!(w.tick(), 8);
    (w, j)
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

fn replay(w: &World, j: &Journal) -> (Journal, World) {
    let bytes = j.encode();
    let (copy, world) = Journal::reopen(&bytes).unwrap();
    assert!(copy.encode() == bytes);
    assert!(world.canonical_bytes().unwrap() == w.canonical_bytes().unwrap());
    (copy, world)
}

fn private(w: &World, j: &Journal) -> (Journal, World) {
    let frame = j.encode_rolling().unwrap();
    assert!(j.encode().is_empty());
    assert!(Journal::reopen(&frame).is_err());
    assert!(Journal::reopen_rolling(&frame, |_| false).is_err());
    let (copy, world) = Journal::reopen_rolling(&frame, |b| b == frame).unwrap();
    assert!(copy.encode_rolling().unwrap() == frame);
    assert!(world.canonical_bytes().unwrap() == w.canonical_bytes().unwrap());
    (copy, world)
}

#[test]
fn a_named_islander_walks_to_a_paid_plot_and_brings_in_the_first_crop() {
    let (mut w, mut j) = aftermath();
    let (_, control) = replay(&w, &j);
    assert!(control.crops().is_none());
    assert_eq!(w.civilizations().towns()[0].food, 17);
    let recovery = respond(&mut w, &mut j).unwrap();
    assert_eq!((recovery.boss, recovery.defeated, recovery.town), (1, 7, 1));
    let Work::Sow {
        plot,
        tile,
        worker: Some(worker),
    } = recovery.work
    else {
        panic!("expected a farmhand")
    };
    assert_eq!((tile, worker), ((28, 28), 2));
    assert_eq!(w.civilizations().towns()[0].food, 15);
    assert_eq!(w.farmhand(1).unwrap().worker, worker);
    assert_eq!(w.farmhand(1).unwrap().plot, plot);
    assert!(recovery
        .describe(&w)
        .contains(&worker_name(worker, Culture::Emberborn)));
    let (mut copy, mut other) = replay(&w, &j);
    silent(&mut other, &mut copy);
    let rolling = j.new_rolling_copy(&w).unwrap();
    let (mut owner, mut restored) = private(&w, &rolling);
    silent(&mut restored, &mut owner);
    for (world, journal) in [
        (&mut w, &mut j),
        (&mut other, &mut copy),
        (&mut restored, &mut owner),
    ] {
        advance(world, journal, 14);
        assert!(world
            .crops()
            .unwrap()
            .plots()
            .iter()
            .any(|p| p.id() == plot && p.is_mature()));
        assert!(!world.crop_receipts().any(|r| r.food > 0));
        advance(world, journal, 15);
        let hand = world
            .civilizations()
            .workers()
            .iter()
            .find(|a| a.id == worker)
            .unwrap();
        assert_eq!((hand.x, hand.y), tile);
        assert!(world.farmhand(1).is_none());
        assert_eq!(
            world
                .crop_receipts()
                .filter(|r| r.id == plot)
                .map(|r| (r.event, r.tick, r.food))
                .collect::<Vec<_>>(),
            [(CropEvent::Matured, 14, 0), (CropEvent::Harvested, 15, 8)]
        );
        advance(world, journal, 16);
        silent(world, journal);
        advance(world, journal, 41);
    }
    assert!(w.canonical_bytes().unwrap() == other.canonical_bytes().unwrap());
    assert!(w.canonical_bytes().unwrap() == restored.canonical_bytes().unwrap());
    assert!(rolling.rolling_parts().unwrap().0 != owner.rolling_parts().unwrap().0);
    private(&restored, &owner);
    replay(&w, &j);
}

#[test]
fn ruined_soil_loses_the_seed_and_prevents_a_second_purchase() {
    let (mut w, mut j) = aftermath();
    let Work::Sow {
        plot, tile: (x, y), ..
    } = respond(&mut w, &mut j).unwrap().work
    else {
        panic!()
    };
    j.commit(
        &mut w,
        Command::Terrain {
            x,
            y,
            tool: Tool::Paint(EntropyMaterial::Sand),
        },
    )
    .unwrap();
    advance(&mut w, &mut j, 16);
    assert!(w
        .crop_receipts()
        .any(|r| r.id == plot && r.event == CropEvent::Failed && r.food == 0));
    assert!(w.farmhand(1).is_none());
    silent(&mut w, &mut j);
    replay(&w, &j);
}

#[test]
fn full_journal_cannot_grant_unrecorded_labor_or_food() {
    let (mut w, mut j) = aftermath();
    // All fixture commands use one fixed record. Leave room for the seed
    // purchase but not the independent assignment.
    let entries = (j.encode().len() - 32) / 32;
    for _ in entries..MAX_COMMANDS - 1 {
        let enabled = !w.civic_expansion();
        j.commit(&mut w, Command::SetCivicExpansion(enabled))
            .unwrap();
    }
    let Work::Sow {
        worker: None, plot, ..
    } = respond(&mut w, &mut j).unwrap().work
    else {
        panic!()
    };
    assert!(w.farmhand(1).is_none());
    assert!(matches!(
        j.commit(&mut w, Command::AssignFarmhand(plot)),
        Err(JournalError::Limit)
    ));
    assert_eq!(w.civilizations().towns()[0].food, 15);
    silent(&mut w, &mut j);
    replay(&w, &j);
}

#[test]
fn quiet_and_occupied_towns_preserve_player_orders() {
    let (mut w, mut j) = island();
    advance(&mut w, &mut j, 8);
    silent(&mut w, &mut j);
    let (mut w, mut j) = aftermath();
    let Receipt::CropPlanted(plot) = j
        .commit(
            &mut w,
            Command::PlantCrop {
                town: 1,
                x: 28,
                y: 28,
            },
        )
        .unwrap()
    else {
        panic!()
    };
    j.commit(&mut w, Command::AssignFarmhand(plot)).unwrap();
    silent(&mut w, &mut j);
    let (mut w, mut j) = aftermath();
    breach(&mut w, &mut j, 28, 29);
    silent(&mut w, &mut j);
}

#[test]
fn peaceful_and_legacy_islands_ignore_even_a_recorded_defeat() {
    for (mut w, mut j) in [
        (
            World::new_peaceful_frontier(9181, Preset::Archipelago, 64).unwrap(),
            Journal::new_peaceful_frontier(9181, Preset::Archipelago, 64).unwrap(),
        ),
        (
            World::new_with_ruleset(9181, Preset::Archipelago, 64, Ruleset::V020).unwrap(),
            Journal::new_with_ruleset(9181, Preset::Archipelago, 64, Ruleset::V020).unwrap(),
        ),
    ] {
        j.commit(
            &mut w,
            Command::Found {
                culture: Culture::Emberborn,
                x: 28,
                y: 29,
            },
        )
        .unwrap();
        let id = breach(&mut w, &mut j, 28, 29);
        defeat(&mut w, &mut j, id);
        advance(&mut w, &mut j, 8);
        silent(&mut w, &mut j);
        replay(&w, &j);
    }
}

#[test]
fn starving_town_cannot_pay_for_seed_and_must_wait_for_a_working_sea_lane() {
    let mut w = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
    let mut j = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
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
    j.commit(
        &mut w,
        Command::Decree {
            a: 1,
            b: 2,
            kind: Decree::Alliance,
        },
    )
    .unwrap();
    advance(&mut w, &mut j, 20);
    let id = breach(&mut w, &mut j, 44, 33);
    for tick in [20, 36] {
        advance(&mut w, &mut j, tick);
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
        if tick == 20 {
            defeat(&mut w, &mut j, id);
        }
        advance(&mut w, &mut j, if tick == 20 { 32 } else { 40 });
        assert!(w
            .voyage_preview(1, 2, VoyagePurpose::Supply)
            .blocker
            .is_some());
        silent(&mut w, &mut j);
    }
    advance(&mut w, &mut j, 48);
    let before = w.civilizations().towns()[0];
    assert_eq!(w.civilizations().towns()[1].food, 0);
    let recovery = respond(&mut w, &mut j).unwrap();
    assert_eq!(
        (recovery.boss, recovery.defeated, recovery.town),
        (id, 27, 2)
    );
    let Work::Provision {
        origin: 1,
        passenger,
    } = recovery.work
    else {
        panic!()
    };
    let after = w.civilizations().towns()[0];
    assert_eq!(after.food, before.food - VOYAGE_FOOD - SUPPLY_FOOD);
    assert_eq!(after.wood, before.wood - VOYAGE_WOOD);
    assert_eq!(w.civilizations().towns()[1].food, 0);
    silent(&mut w, &mut j);
    let (mut copy, mut other) = replay(&w, &j);
    for tick in [56, 64, 72, 80] {
        advance(&mut w, &mut j, tick);
        silent(&mut w, &mut j);
    }
    let receipts: Vec<_> = w
        .civilizations()
        .maritime_events()
        .filter(|e| e.purpose == VoyagePurpose::Supply)
        .map(|e| (e.kind, e.tick, e.cargo_food, e.passenger))
        .collect();
    assert_eq!(
        receipts,
        [
            (MaritimeKind::Launched, 48, 12, passenger),
            (MaritimeKind::Delivered, 61, 12, passenger),
            (MaritimeKind::Returned, 74, 0, passenger),
        ]
    );
    advance(&mut other, &mut copy, 80);
    assert!(other.canonical_bytes().unwrap() == w.canonical_bytes().unwrap());
}
