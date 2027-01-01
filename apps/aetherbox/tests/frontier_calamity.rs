//! End-to-end Frontier checkpoint tests. Each trusted restore compares the
//! exact bytes from its own owner. Ordinary file import only sees ABJF.
use aetherbox::{
    calamities::{CalamityKind, ReceiptKind},
    civilizations::Culture,
    journal::{Command, Journal, Receipt},
    local_checkpoint_payload::{capture_local_payload, reopen_local_payload},
    Preset, World,
};
use eidolith::{boss_engine::BossActionState, nexus::crc32_ieee};

fn new_world() -> (Journal, World) {
    (
        Journal::new_frontier(9181, Preset::Watershed, 64).unwrap(),
        World::new_frontier(9181, Preset::Watershed, 64).unwrap(),
    )
}

fn same(a: &World, b: &World) {
    assert_eq!(a.tick(), b.tick());
    assert_eq!(a.calamities().state_hash(), b.calamities().state_hash());
    assert_eq!(a.calamities().projectiles(), b.calamities().projectiles());
    assert_eq!(
        a.calamities().terrain_reactions(),
        b.calamities().terrain_reactions()
    );
    assert!(a.calamities().receipts().eq(b.calamities().receipts()));
    assert_eq!(
        a.civilizations().state_hash(),
        b.civilizations().state_hash()
    );
    assert!(a.canonical_bytes().unwrap() == b.canonical_bytes().unwrap());
}

fn cold(j: &Journal, w: &World) -> (Journal, World) {
    let bytes = j.encode_rolling().unwrap();
    let (r, u) = Journal::reopen_rolling(&bytes, |b| b == bytes).unwrap();
    assert!(r.encode_rolling().unwrap() == bytes);
    same(w, &u);
    (r, u)
}

fn check_payload(j: &Journal, w: &World) -> Vec<u8> {
    let portable = j.encode();
    let frame = capture_local_payload(w, j).unwrap();
    let (r, u) =
        reopen_local_payload(&portable, &frame, |p, f| p == portable && f == frame).unwrap();
    same(w, &u);
    assert!(frame == capture_local_payload(&u, &r).unwrap());
    frame
}

#[test]
fn summon_inside_rolling_play_then_restore_both_rigs_and_in_flight_shots() {
    let (mut portable, mut control) = new_world();
    let (mut journal, mut world) = new_world();
    journal.roll_frontier(&world).unwrap();
    for cmd in [
        Command::Summon {
            kind: CalamityKind::Cindercoil,
            x: 31,
            y: 33,
        },
        Command::Summon {
            kind: CalamityKind::Flintskitter,
            x: 34,
            y: 29,
        },
        Command::DriveCalamity {
            id: 1,
            dx: -1,
            dy: -1,
        },
        Command::DriveCalamity {
            id: 2,
            dx: 1,
            dy: 0,
        },
        Command::CalamityBurst {
            id: 1,
            dx: -1,
            dy: 0,
        },
        Command::CalamityBurst {
            id: 2,
            dx: 0,
            dy: 1,
        },
    ] {
        let receipt = journal.commit(&mut world, cmd).unwrap();
        assert_eq!(portable.commit(&mut control, cmd).unwrap(), receipt);
    }
    assert_eq!(world.calamities().projectiles().len(), 6);
    world.take_sound_events();
    control.take_sound_events();
    (journal, world) = cold(&journal, &world); // Summons in the command tail.
    journal.roll_frontier(&world).unwrap();
    (journal, world) = cold(&journal, &world); // Summons in the immutable base.
    let prior = journal.encode_rolling().unwrap();
    assert!(journal
        .commit(
            &mut world,
            Command::CalamityBurst {
                id: 1,
                dx: 0,
                dy: 1
            }
        )
        .is_err());
    assert!(prior == journal.encode_rolling().unwrap());

    let mut reactions = 0;
    for t in 1..=100 {
        journal.advance(&mut world).unwrap();
        portable.advance(&mut control).unwrap();
        if matches!(t, 31 | 62 | 95) {
            for cmd in [
                Command::CalamityBurst {
                    id: 1,
                    dx: 1,
                    dy: 0,
                },
                Command::CalamityBurst {
                    id: 2,
                    dx: 1,
                    dy: 1,
                },
            ] {
                let got = journal.commit(&mut world, cmd).unwrap();
                assert_eq!(got, portable.commit(&mut control, cmd).unwrap());
            }
        }
        world.take_sound_events();
        control.take_sound_events();
        same(&world, &control);
        let impacts = world.calamities().terrain_reactions().len();
        if matches!(t, 1 | 32 | 33 | 64 | 65 | 96 | 97 | 100) || impacts > 0 && reactions == 0 {
            assert!(
                check_payload(&portable, &control)
                    == capture_local_payload(&world, &portable).unwrap()
            );
            (journal, world) = cold(&journal, &world);
            let (base, tail) = journal.rolling_parts().unwrap();
            println!(
                "tick={t} base={} tail={} live_shots={} reactions={impacts}",
                base.len(),
                tail.len(),
                world.calamities().projectiles().len()
            );
        }
        reactions += impacts;
    }
    assert!(reactions > 0);
    assert!(world
        .calamities()
        .receipts()
        .any(|r| matches!(r.kind, ReceiptKind::Telegraph { .. })));
    same(&world, &Journal::reopen(&portable.encode()).unwrap().1);
}

#[test]
fn defeat_replacement_and_projectiles_from_a_retired_actor_survive_compaction() {
    let (mut j, mut w) = new_world();
    for cmd in [
        Command::Summon {
            kind: CalamityKind::Cindercoil,
            x: 31,
            y: 33,
        },
        Command::Summon {
            kind: CalamityKind::Flintskitter,
            x: 34,
            y: 29,
        },
        Command::DriveCalamity {
            id: 1,
            dx: 0,
            dy: 0,
        },
    ] {
        j.commit(&mut w, cmd).unwrap();
    }
    for tick in 0..32 {
        if tick % 6 == 0 {
            j.commit(
                &mut w,
                Command::CalamityBurst {
                    id: 1,
                    dx: -1,
                    dy: 0,
                },
            )
            .unwrap();
        }
        let actor = &w.calamities().encounters()[0].boss;
        // Break the guard, then target the newly exposed core.
        let part = actor
            .parts
            .iter()
            .find(|p| p.id == 2 && !p.broken)
            .unwrap_or(&actor.parts[0]);
        let (x, y) = (part.world_x as u16, part.world_y as u16);
        j.commit(&mut w, Command::Ward { id: 1, x, y }).unwrap();
        if w.calamities().encounters()[0].boss.action_state == BossActionState::Defeated {
            break;
        }
        j.advance(&mut w).unwrap();
    }
    assert!(w
        .calamities()
        .receipts()
        .any(|r| matches!(r.kind, ReceiptKind::Defeated)));
    assert!(w
        .calamities()
        .receipts()
        .any(|r| matches!(r.kind, ReceiptKind::PartBroken { .. })));
    assert!(w.calamities().encounters()[0].drive_intent().is_none());
    assert!(!w.calamities().projectiles().is_empty());
    w.take_sound_events();
    check_payload(&j, &w);
    let (mut copy, mut resumed) = cold(&j.new_rolling_copy(&w).unwrap(), &w);
    let summon = Command::Summon {
        kind: CalamityKind::Cindercoil,
        x: 28,
        y: 29,
    };
    assert_eq!(j.commit(&mut w, summon).unwrap(), Receipt::Summoned(3));
    assert_eq!(
        copy.commit(&mut resumed, summon).unwrap(),
        Receipt::Summoned(3)
    );
    copy.roll_frontier(&resumed).unwrap();
    (copy, resumed) = cold(&copy, &resumed);
    assert_eq!(resumed.calamities().encounters()[0].boss.id, 2);
    for _ in 0..70 {
        j.advance(&mut w).unwrap();
        copy.advance(&mut resumed).unwrap();
        same(&w, &resumed);
    }
    assert!(resumed
        .calamities()
        .receipts()
        .any(|r| r.boss == 1 && r.kind == ReceiptKind::Defeated));
    same(&w, &cold(&copy, &resumed).1);
}

#[test]
fn invalid_owner_never_installs_and_portable_replay_remains_available() {
    let (mut j, mut w) = new_world();
    j.commit(
        &mut w,
        Command::Summon {
            kind: CalamityKind::Flintskitter,
            x: 31,
            y: 33,
        },
    )
    .unwrap();
    w.take_sound_events();
    let portable = j.encode();
    let frame = check_payload(&j, &w);
    assert!(reopen_local_payload(&portable, &frame, |_, _| false).is_err());
    let scene = frame.windows(4).rposition(|x| x == b"FCE1").unwrap();
    // Syntactically intact outer frame, structurally invalid nested owner.
    for offset in [4, 6, 14, 18, 22, 23] {
        let mut invalid = frame.clone();
        invalid[scene + offset] = 255;
        let end = invalid.len() - 4;
        let checksum = crc32_ieee(&invalid[..end]);
        invalid[end..].copy_from_slice(&checksum.to_le_bytes());
        assert!(
            reopen_local_payload(&portable, &invalid, |a, b| a == portable && b == invalid)
                .is_err()
        );
        assert!(capture_local_payload(&w, &j).unwrap() == frame);
    }
    let (mut control, mut fallback) = Journal::reopen(&portable).unwrap();
    same(&w, &fallback);
    j.advance(&mut w).unwrap();
    control.advance(&mut fallback).unwrap();
    same(&w, &fallback);
}

#[test]
fn fortified_defenders_receive_hits_and_fight_back_before_and_after_restore() {
    let (mut journal, mut world) = new_world();
    for (culture, x, y) in [
        (Culture::Verdant, 31, 33),
        (Culture::Stonekin, 34, 29),
        (Culture::Emberborn, 28, 29),
        (Culture::Dawnfolk, 33, 23),
    ] {
        journal
            .commit(&mut world, Command::Found { culture, x, y })
            .unwrap();
    }
    // Pay normal fort costs, then summon beside a resident using only
    // commands available in the portable journal.
    let boss = loop {
        assert!(world.tick() < 256, "no eligible fort");
        journal.advance(&mut world).unwrap();
        for town in 1..=4 {
            if !world.civilizations().is_fortified(town) {
                let _ = journal.commit(&mut world, Command::Fortify(town));
            }
        }
        let sites: Vec<_> = world
            .civilizations()
            .workers()
            .iter()
            .filter(|w| world.civilizations().is_fortified(w.town))
            .map(|w| (w.x, w.y))
            .collect();
        if let Some(id) = sites.into_iter().find_map(|(x, y)| {
            match journal.commit(
                &mut world,
                Command::Summon {
                    kind: CalamityKind::Cindercoil,
                    x,
                    y,
                },
            ) {
                Ok(Receipt::Summoned(id)) => Some(id),
                _ => None,
            }
        }) {
            break id;
        }
    };
    journal
        .commit(
            &mut world,
            Command::DriveCalamity {
                id: boss,
                dx: 0,
                dy: 0,
            },
        )
        .unwrap();
    let mut clashes = 0;
    let mut volleys = 0;
    let mut losses = 0;
    let mut effects = 0;
    for turn in 0..48 {
        if turn % 6 == 0 {
            journal
                .commit(
                    &mut world,
                    Command::CalamityBurst {
                        id: boss,
                        dx: 0,
                        dy: 1,
                    },
                )
                .unwrap();
        }
        world.take_sound_events();
        let candidate = journal.new_rolling_copy(&world).unwrap();
        let (mut after_j, mut after) = cold(&candidate, &world);
        let before: Vec<_> = world
            .civilizations()
            .workers()
            .iter()
            .map(|w| (w.id, w.hp))
            .collect();
        journal.advance(&mut world).unwrap();
        after_j.advance(&mut after).unwrap();
        same(&world, &after);
        for receipt in world
            .calamities()
            .receipts()
            .filter(|r| r.tick == world.tick())
        {
            match receipt.kind {
                ReceiptKind::DefenderHit {
                    worker_id,
                    damage_tenths,
                } => {
                    assert!(damage_tenths > 0);
                    clashes += 1;
                    let old = before
                        .iter()
                        .find(|(id, _)| *id == worker_id)
                        .map(|(_, hp)| *hp);
                    let now = world
                        .civilizations()
                        .workers()
                        .iter()
                        .find(|w| w.id == worker_id)
                        .map_or(0, |w| w.hp);
                    losses += usize::from(old.is_some_and(|hp| now < hp));
                }
                ReceiptKind::Ward { damage_tenths, .. } if damage_tenths > 0 => {
                    // No Ward commands were submitted. The native defender
                    // selection and actual hitbox damage produced this event.
                    volleys += 1;
                }
                _ => (),
            }
        }
        effects += world.calamities().terrain_reactions().len();
        if (losses != 0 && volleys != 0 && effects != 0)
            || world.calamities().encounters()[0].boss.action_state == BossActionState::Defeated
        {
            break;
        }
    }
    world.take_sound_events();
    println!("fort tick={} swept_hit_receipts={clashes} hp_loss_receipts={losses} counter_volleys={volleys} terrain_effects={effects}", world.tick());
    assert!(clashes > 0 && volleys > 0 && losses > 0 && effects > 0);
    check_payload(&journal, &world);
    let mut resumed = cold(&journal.new_rolling_copy(&world).unwrap(), &world);
    for _ in 0..8 {
        journal.advance(&mut world).unwrap();
        resumed.0.advance(&mut resumed.1).unwrap();
        same(&world, &resumed.1);
    }
    same(&world, &Journal::reopen(&journal.encode()).unwrap().1);
}
