// SPDX-License-Identifier: Apache-2.0
use super::*;
use crate::{civilizations::Culture, journal::MAX_COMMANDS, Preset, Ruleset};

fn four() -> (World, Journal) {
    let mut w = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
    let mut j = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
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

fn advance(w: &mut World, j: &mut Journal, to: u64) {
    while w.tick() < to {
        j.advance(w).unwrap();
    }
    assert_eq!(w.tick(), to);
}

fn silent(w: &mut World, j: &mut Journal) {
    let before = w.canonical_bytes().unwrap();
    let journal = j.encode();
    let private = j.rolling_parts();
    assert_eq!(respond(w, j), None);
    assert!(before == w.canonical_bytes().unwrap());
    assert!(journal == j.encode());
    assert!(private == j.rolling_parts());
}

#[test]
fn founder_stone_courier_and_builder_have_different_evidence() {
    let (mut w, mut j) = four();
    assert_eq!(roll(&w, 8), vec![]);
    advance(&mut w, &mut j, 23);
    let founder = earned(&w, 15);
    assert!(founder
        .iter()
        .any(|h| h.deed == Deed::Founded && h.town == 5 && h.tick == 23));
    advance(&mut w, &mut j, 63);
    assert!(w
        .civilizations()
        .caravan_events()
        .any(|e| e.crew == 14 && e.kind == CaravanEventKind::Exchanged));
    assert!(!earned(&w, 14)
        .iter()
        .any(|h| matches!(h.deed, Deed::BroughtStone { .. })));
    advance(&mut w, &mut j, 70);
    assert_eq!(title(&w, 14), Some("Stone Courier"));
    let event = *w
        .civilizations()
        .caravan_events()
        .find(|e| e.crew == 14 && completed(e))
        .unwrap();
    assert_eq!((event.destination, event.units), (1, 2));
    assert!(!completed(&CaravanEvent {
        cargo: Cargo::Timber,
        ..event
    }));
    assert!(!completed(&CaravanEvent { units: 0, ..event }));
    assert!(!completed(&CaravanEvent {
        kind: CaravanEventKind::Refunded,
        ..event
    }));
    advance(&mut w, &mut j, 78);
    let before = w.canonical_bytes().unwrap();
    let report = inspect(&w, 14).unwrap();
    assert!(report.contains("Hearthwright") && report.contains("tick 78"));
    assert!(report.contains("Stone Courier") && report.contains("tick 70"));
    assert_eq!(report.lines().count(), 2);
    assert_eq!(inspect(&w, 0), None);
    assert_eq!(title(&w, u32::MAX), None);
    let honors = roll(&w, usize::MAX);
    assert_eq!(roll(&w, 0), vec![]);
    assert_eq!(roll(&w, 2), honors[..2]);
    assert!(honors.windows(2).all(|p| p[0].tick >= p[1].tick));
    assert_eq!(
        honors
            .iter()
            .map(|h| h.worker)
            .collect::<BTreeSet<_>>()
            .len(),
        honors.len()
    );
    for h in honors {
        assert!(h.describe(&w).contains(&name(&w, h.worker)));
        assert_eq!(h.describe(&w).lines().count(), 1);
    }
    assert!(before == w.canonical_bytes().unwrap());
}

#[test]
fn captain_recalls_a_real_route_and_only_his_army_turns_back() {
    let (mut w, mut j) = four();
    advance(&mut w, &mut j, 156);
    silent(&mut w, &mut j);
    advance(&mut w, &mut j, 160);
    assert_eq!(w.civilizations().relation(1, 3), Some(Relation::War));
    silent(&mut w, &mut j);
    advance(&mut w, &mut j, 172);
    assert_eq!(w.civilizations().campaign_role(14), Some((1, true)));
    let moved = w
        .civilizations()
        .caravan_events()
        .find(|e| e.crew == 18 && completed(e))
        .unwrap();
    assert_ne!(alive(&w, 18).unwrap().town, moved.origin);
    assert!(petition(&w, moved).is_none());
    let route = *w
        .civilizations()
        .caravan_events()
        .find(|e| e.crew == 14 && completed(e))
        .unwrap();
    assert_eq!(route.tick, 70);
    for invalid in [
        CaravanEvent { tick: 43, ..route },
        CaravanEvent { tick: 160, ..route },
        CaravanEvent {
            destination: 4,
            ..route
        },
        CaravanEvent { crew: 0, ..route },
        CaravanEvent {
            cargo: Cargo::Timber,
            ..route
        },
    ] {
        assert!(petition(&w, &invalid).is_none());
    }
    let before = j.encode();
    let (mut ctrl_j, mut ctrl) = Journal::reopen(&before).unwrap();
    assert_eq!(
        w.civilizations()
            .campaigns()
            .iter()
            .find(|a| a.origin == 3)
            .unwrap()
            .first_contact,
        Some(171)
    );
    let a = respond(&mut w, &mut j).unwrap();
    assert_eq!(
        a,
        Appeal {
            worker: 14,
            town: 3,
            partner: 1,
            returned: 70,
            tick: 172,
            captain: true
        }
    );
    println!("{}", a.describe(&w));
    assert_eq!(j.encode().len(), before.len() + 32);
    assert_eq!(
        w.civilizations().accord(1, 3),
        Some(Accord::Truce { until_tick: 236 })
    );
    assert_eq!(w.civilizations().relation(2, 4), Some(Relation::War));
    silent(&mut w, &mut j);
    advance(&mut ctrl, &mut ctrl_j, 173);
    assert_eq!(ctrl.civilizations().relation(1, 3), Some(Relation::War));
    advance(&mut w, &mut j, 173);
    let c = w.civilizations();
    assert!(c
        .campaigns()
        .iter()
        .any(|a| a.origin == 3 && a.phase == CampaignPhase::Return));
    assert!(c
        .campaigns()
        .iter()
        .any(|a| a.origin == 2 && a.phase == CampaignPhase::March));
    let data = j.encode();
    let (restored, other) = Journal::reopen(&data).unwrap();
    assert!(data == restored.encode());
    assert!(other.canonical_bytes().unwrap() == w.canonical_bytes().unwrap());
    assert_eq!(roll(&other, 24), roll(&w, 24));
}

#[test]
fn a_private_copy_keeps_proof_and_the_decree_across_rollover() {
    let (mut w, mut j) = four();
    advance(&mut w, &mut j, 164);
    let mut local = j.new_rolling_copy(&w).unwrap();
    advance(&mut w, &mut local, 172);
    let data = local.encode_rolling().unwrap();
    let (mut j2, mut w2) = Journal::reopen_rolling(&data, |bytes| bytes == data).unwrap();
    assert_eq!(roll(&w2, 48), roll(&w, 48));
    let appeal = respond(&mut w2, &mut j2).unwrap();
    assert_eq!(Some(appeal), respond(&mut w, &mut local));
    advance(&mut w2, &mut j2, 197);
    advance(&mut w, &mut local, 197);
    let frame = local.encode_rolling().unwrap();
    assert!(frame == j2.encode_rolling().unwrap());
    let (_, again) = Journal::reopen_rolling(&frame, |bytes| bytes == frame).unwrap();
    assert_eq!(
        again.civilizations().accord(1, 3),
        Some(Accord::Truce { until_tick: 236 })
    );
    assert_eq!(roll(&again, 24), roll(&w, 24));
    assert!(again.canonical_bytes().unwrap() == w.canonical_bytes().unwrap());
}

#[test]
fn a_full_journal_cannot_force_a_truce() {
    let (mut w, mut j) = four();
    advance(&mut w, &mut j, 172);
    let entries = (j.encode().len() - 32) / 32;
    for _ in entries..MAX_COMMANDS {
        let enabled = !w.civic_expansion();
        j.commit(&mut w, Command::SetCivicExpansion(enabled))
            .unwrap();
    }
    silent(&mut w, &mut j);
    assert_eq!(w.civilizations().relation(1, 3), Some(Relation::War));
}

#[test]
fn legacy_and_peaceful_worlds_never_appeal() {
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
        advance(&mut w, &mut j, 12);
        silent(&mut w, &mut j);
    }
}
