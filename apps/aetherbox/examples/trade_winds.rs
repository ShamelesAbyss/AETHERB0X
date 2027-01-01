// SPDX-License-Identifier: Apache-2.0
//! One delivery changes a three-town contact map. Accept an optional new
//! directory for playable backups before and after the player's choice.

use aetherbox::{
    civilizations::{worker_name, CaravanError, Culture, Decree, EventKind},
    journal::{Command, Journal, JournalError, Receipt},
    three_hearths::{self, EMBERBORN_TOWN as EAST, STONEKIN_TOWN as NORTH, VERDANT_TOWN as WEST},
    trade_winds::{Exchange, Hub, Interruption, TradeWinds},
    Tool, World, WorldError,
};
use std::{error::Error, fs, io::Write, path::PathBuf};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn advance(journal: &mut Journal, world: &mut World, tick: u64) -> Result<()> {
    while world.tick() < tick {
        journal.advance(world)?;
    }
    assert_eq!(world.tick(), tick);
    Ok(())
}

fn checked_backup(journal: &Journal, world: &World) -> Result<Vec<u8>> {
    let bytes = journal.encode();
    let state = world.canonical_bytes()?;
    let map = world.trade_winds(0);
    assert!(world.canonical_bytes()? == state);
    assert_eq!(journal.encode(), bytes);
    let (cold_journal, cold) = Journal::reopen(&bytes)?;
    assert_eq!(cold_journal.encode(), bytes);
    assert!(cold.canonical_bytes()? == state);
    assert_eq!(cold.trade_winds(0), map);
    Ok(bytes)
}

fn through_ashreach(map: &TradeWinds) {
    assert_eq!(map.links.len(), 2);
    assert_eq!(
        map.hubs,
        vec![Hub {
            town: EAST,
            groups: vec![vec![WEST], vec![NORTH]]
        }]
    );
    assert!(map
        .links
        .iter()
        .all(|l| matches!(l.interruption, Interruption::Split { .. })));
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    let folder = args.next().map(PathBuf::from);
    if args.next().is_some() {
        return Err("usage: trade_winds [new directory for three backups]".into());
    }
    let (mut j, mut w) = three_hearths::prepare()?;
    assert_eq!(w.tick(), 8);
    // Grade the three steep approaches in steps of 120 cm. No path, crew,
    // supplies or completed journeys are injected into the world.
    for (x, y, n) in [
        (20, 25, 2),
        (20, 26, 1),
        (20, 31, 2),
        (20, 30, 1),
        (27, 31, 2),
        (27, 30, 1),
    ] {
        for _ in 0..n {
            j.commit(
                &mut w,
                Command::Terrain {
                    x,
                    y,
                    tool: Tool::Raise,
                },
            )?;
        }
    }
    for (a, b) in [(WEST, NORTH), (WEST, EAST), (NORTH, EAST)] {
        j.commit(
            &mut w,
            Command::Decree {
                a,
                b,
                kind: Decree::Alliance,
            },
        )?;
    }
    assert!(w.trade_winds(0).links.is_empty());
    println!("TRADE WINDS   ·   Three Hearths   ·   Seed {}", w.seed());
    println!("  8   Three alliances. No deliveries yet.");

    advance(&mut j, &mut w, 41)?;
    j.commit(
        &mut w,
        Command::Supply {
            origin: WEST,
            destination: EAST,
        },
    )?;
    advance(&mut j, &mut w, 47)?;
    assert!(w.trade_winds(0).links.is_empty());
    advance(&mut j, &mut w, 48)?;
    let sea = w.trade_winds(0);
    assert_eq!(sea.groups, vec![vec![WEST, EAST], vec![NORTH]]);
    let delivery = sea.links[0].deliveries[0];
    assert_eq!((delivery.from, delivery.to), (WEST, EAST));
    let Exchange::SupplyShip { passenger, rations } = delivery.goods else {
        return Err("Expected a ship unloading in Ashreach".into());
    };
    println!(" 48   Worker #{passenger} delivers {rations} food from Willowhollow to Ashreach.");

    advance(&mut j, &mut w, 64)?;
    j.commit(
        &mut w,
        Command::LandCaravan {
            origin: EAST,
            destination: NORTH,
        },
    )?;
    advance(&mut j, &mut w, 78)?;
    assert_eq!(w.trade_winds(0).links.len(), 1);
    advance(&mut j, &mut w, 79)?;
    through_ashreach(&w.trade_winds(0));
    println!(
        " 79   Ashreach delivers timber to Cairnwatch. The other two towns now share one contact."
    );

    let dispatch = Command::LandCaravan {
        origin: NORTH,
        destination: WEST,
    };
    advance(&mut j, &mut w, 127)?;
    let before = j.encode();
    assert!(matches!(
        j.commit(&mut w, dispatch),
        Err(JournalError::World(WorldError::CaravanRejected(
            CaravanError::NoCrew
        )))
    ));
    assert_eq!(before, j.encode());
    println!("127   No eligible crew is at Cairnwatch’s hearth.");
    advance(&mut j, &mut w, 128)?;
    let decision = checked_backup(&j, &w)?;
    let (mut hold_j, mut hold) = Journal::reopen(&decision)?;
    advance(&mut hold_j, &mut hold, 144)?;
    through_ashreach(&hold.trade_winds(0));
    let wait = checked_backup(&hold_j, &hold)?;

    let Receipt::LandCaravan(id) = j.commit(&mut w, dispatch)? else {
        return Err("Expected an accepted caravan order".into());
    };
    let civ = w.civilizations();
    let crew = civ.caravans().iter().find(|c| c.id == id).unwrap().crew;
    assert!(civ.events().any(|e| e.tick == 128
        && e.town == NORTH
        && e.kind == EventKind::Birth
        && e.value == crew));
    assert!(civ
        .events()
        .any(|e| e.tick == 128 && e.town == NORTH && e.kind == EventKind::House));
    println!(
        "128   Cairnwatch gains a house. A new worker, {} #{crew}, can take the caravan.",
        worker_name(crew, Culture::Stonekin)
    );
    advance(&mut j, &mut w, 135)?;
    through_ashreach(&w.trade_winds(0));
    advance(&mut j, &mut w, 136)?;
    let triangle = w.trade_winds(0);
    assert_eq!(triangle.links.len(), 3);
    assert!(triangle.hubs.is_empty());
    assert!(triangle
        .links
        .iter()
        .all(|l| matches!(l.interruption, Interruption::Alternative(_))));
    let new_link = triangle
        .links
        .iter()
        .find(|l| (l.a, l.b) == (WEST, NORTH))
        .unwrap();
    assert_eq!(
        new_link.deliveries[0].goods,
        Exchange::CaravanTimber {
            caravan: id,
            units: 2
        }
    );
    println!("136   Two timber reach Willowhollow. Every pair now has another chain of contacts.");
    advance(&mut j, &mut w, 144)?;
    let map = w.trade_winds(0);
    let last = map
        .links
        .iter()
        .flat_map(|l| &l.deliveries)
        .max_by_key(|d| d.tick)
        .unwrap();
    assert_eq!((last.tick, last.from, last.to), (144, WEST, NORTH));
    assert_eq!(
        last.goods,
        Exchange::CaravanStone {
            caravan: id,
            units: 2
        }
    );
    let travel = checked_backup(&j, &w)?;
    println!("144   Two stone arrive back in Cairnwatch.");
    println!("\nWait at 128   ·   Ashreach remains the only link between its two partners.");
    println!("Send at 128   ·   All three towns have exchanged directly by tick 136.");
    let recent = w.trade_winds(49);
    assert_eq!(
        recent.hubs.iter().map(|h| h.town).collect::<Vec<_>>(),
        vec![NORTH]
    );
    println!("\nCount only ticks 49–144 and Cairnwatch becomes the hub. The ship unloaded one tick earlier.");
    println!("These links describe recorded contact. They cannot promise a road is still open.");

    if let Some(dir) = folder {
        fs::create_dir(&dir)?;
        for (name, bytes) in [
            ("decision-128.abj", decision),
            ("wait-144.abj", wait),
            ("send-144.abj", travel),
        ] {
            fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(dir.join(name))?
                .write_all(&bytes)?;
        }
        println!("Verified backups written to {}", dir.display());
    }
    Ok(())
}
