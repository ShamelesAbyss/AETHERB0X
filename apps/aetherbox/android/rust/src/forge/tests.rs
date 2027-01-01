// SPDX-License-Identifier: Apache-2.0
use super::*;
use aetherbox::local_checkpoint_payload::{capture_local_payload, reopen_local_payload};
use std::{collections::BTreeSet, time::Instant};

const HIGH: u64 = 13_762_283_057_876_645_407;
fn check_cells(a: &World, b: &World) {
    assert_eq!(
        (a.seed(), a.side(), a.tick()),
        (b.seed(), b.side(), b.tick())
    );
    for y in 0..a.side() {
        for x in 0..a.side() {
            assert_eq!(a.cell(x, y), b.cell(x, y), "tile {x},{y}");
        }
    }
}
fn resume(w: &World, j: &Journal) {
    let bytes = j.encode();
    let start = Instant::now();
    let payload = capture_local_payload(w, j).expect("Worldforge local checkpoint");
    let save = start.elapsed();
    let start = Instant::now();
    let (mut fast, mut restored) =
        reopen_local_payload(&bytes, &payload, |_, _| true).expect("cold local reopen");
    let cold = start.elapsed();
    let start = Instant::now();
    let (mut full, mut replay) = Journal::reopen(&bytes).expect("full historical replay");
    eprintln!("WFA preset={} side={} tick={} animals={} homes={} people={} journal={} checkpoint={} save_ms={} restore_ms={} replay_ms={}",
        bytes[14],w.side(),w.tick(),w.bestiary().individuals().len(),w.civilizations().towns().len(),w.civilizations().workers().len(),
        bytes.len(),payload.len(),save.as_millis(),cold.as_millis(),start.elapsed().as_millis());
    check_cells(w, &restored);
    check_cells(w, &replay);
    assert!(w.canonical_bytes().unwrap() == restored.canonical_bytes().unwrap());
    assert!(w.canonical_bytes().unwrap() == replay.canonical_bytes().unwrap());
    assert_eq!(full.encode(), fast.encode());
    for _ in 0..3 {
        fast.advance(&mut restored).unwrap();
        full.advance(&mut replay).unwrap();
    }
    assert!(replay.canonical_bytes().unwrap() == restored.canonical_bytes().unwrap());
}
#[test]
fn atlas_matches_installed_world_and_survives_reopen() {
    let mut sizes = BTreeSet::new();
    for id in 10..=15 {
        let seed = if id == 12 {
            11_513_014_200_915_312_508
        } else {
            HIGH
        };
        let flags = 0x2700 | id;
        let (preview, j) = prepare(seed, flags, 64).unwrap();
        assert_eq!(&j.encode()[..4], b"ABJF");
        assert_eq!(&j.encode()[14..16], &[(id - 3) as u8, 0xa1]);
        assert!(preview.civic_expansion() && preview.population().is_none());
        assert!(preview.civilizations().towns().len() >= 4);
        assert!(preview.bestiary().individuals().len() > 1);
        assert_eq!(preview.seed(), seed);
        let mut packet = vec![0; 64 * 64 * 4 + 4096];
        let n =
            unsafe { ab_android_forge_preview(seed, flags, 64, packet.as_mut_ptr(), packet.len()) };
        assert_eq!(&packet[..4], b"WFA1");
        assert_eq!(&packet[..n], chart(&preview, id));
        let raw = super::super::ab_android_create_sized(seed, flags, false, 64);
        assert!(!raw.is_null());
        let host = unsafe { Box::from_raw(raw) };
        check_cells(&preview, &host.world);
        assert_eq!(host.journal.encode(), j.encode());
        assert_eq!(chart(&host.world, id), packet[..n]);
        assert!(host.world.canonical_bytes().unwrap() == preview.canonical_bytes().unwrap());
        for t in host.world.civilizations().towns() {
            sizes.insert(host.world.civilizations().population(t.id));
        }
        resume(&preview, &j);
    }
    assert!(sizes.len() >= 3, "repeated founding population {sizes:?}");
}
#[test]
fn laws_do_not_reroll_the_shores_or_change_the_food_web() {
    let (a, _) = prepare(HIGH, 0x270a, 64).unwrap();
    for flag in [0x2f0a, 0x670a, 0x6f0a] {
        let (b, j) = prepare(HIGH, flag, 64).unwrap();
        check_cells(&a, &b);
        assert_eq!(a.bestiary(), b.bestiary());
        assert_eq!(a.civilizations().towns(), b.civilizations().towns());
        assert!(Journal::reopen(&j.encode()).is_ok());
    }
    for flag in [0x250a, 0x2510] {
        let (w, mut j) = prepare(u64::MAX, flag, 64).unwrap();
        let mut w = w;
        for _ in 0..9 {
            j.advance(&mut w).unwrap();
        }
        assert_eq!(w.bestiary().individuals().len(), 0);
        assert!(w.civilizations().towns().is_empty());
        assert!(Journal::reopen(&j.encode()).is_ok());
    }
    let mut small = [0xa5; 32];
    for (flag, side) in [
        (0x2710, 64),
        (0x270a, 32),
        (0x2709, 64),
        (0x270a, 64),
        (0x1270a, 64),
    ] {
        assert_eq!(
            unsafe { ab_android_forge_preview(HIGH, flag, side, small.as_mut_ptr(), small.len()) },
            0
        );
        assert_eq!(small, [0xa5; 32]);
    }
    assert!(super::super::ab_android_create_sized(HIGH, 0x270a, true, 64).is_null());
}
#[test]
fn animals_and_families_share_a_live_checkpoint() {
    let (mut w, mut j) = prepare(HIGH, 0x270a, 64).unwrap();
    for _ in 0..72 {
        j.advance(&mut w).unwrap();
    }
    w.take_sound_events();
    resume(&w, &j);
}

#[test]
fn island_trade_moves_real_cargo_and_returns_the_sailor() {
    use aetherbox::civilizations::{MaritimeKind, VoyagePurpose};
    let (mut w, mut j) = prepare(HIGH, 0x270a, 64).unwrap();
    assert_eq!(w.civilizations().known_pairs(), 0);
    let mut trip = None;
    let mut delivered = false;
    for tick in 1..=192 {
        j.advance(&mut w).unwrap();
        let civ = w.civilizations();
        for e in civ.maritime_events().rev().take_while(|e| e.tick == tick) {
            if e.purpose != VoyagePurpose::Supply {
                continue;
            }
            let identity = (e.origin, e.destination, e.passenger);
            if trip.is_none() && e.kind == MaritimeKind::Launched {
                let tile = |id| {
                    let t = civ.towns().iter().find(|t| t.id == id).unwrap();
                    t.y as usize * 64 + t.x as usize
                };
                // Even granting every dry tile as walkable, no path joins these halls.
                let land: Vec<_> = (0..64 * 64)
                    .map(|i| {
                        let (x, y) = at(i, 64);
                        w.cell(x, y).unwrap().water_mu <= 32
                    })
                    .collect();
                let (labels, _) = components(&land, 64);
                let (a, b) = (tile(e.origin), tile(e.destination));
                if land[a] && land[b] && labels[a] != labels[b] {
                    assert!(civ.knows(e.origin, e.destination));
                    assert!(e.cargo_food > 0);
                    trip = Some(identity);
                }
            }
            if trip == Some(identity) {
                match e.kind {
                    MaritimeKind::Delivered => {
                        assert!(e.cargo_food > 0);
                        delivered = true;
                    }
                    MaritimeKind::Returned if delivered => return,
                    _ => {}
                }
            }
        }
    }
    panic!("missing completed inter-island supply run, trip={trip:?}, delivered={delivered}");
}
#[test]
#[ignore = "local multi-scale gameplay qualification"]
fn survey_installed_atlas() {
    for side in [64, 96, 128, 256] {
        for id in 10..=15 {
            let seed = if id == 12 {
                11_513_014_200_915_312_508
            } else {
                HIGH
            };
            let start = Instant::now();
            let (mut w, mut j) = prepare(seed, 0x2700 | id, side).unwrap();
            let _map = chart(&w, id);
            eprintln!(
                "WFA chart {side} {id} ms={} wildlife={} sites={:?}",
                start.elapsed().as_millis(),
                w.bestiary().individuals().len(),
                w.civilizations()
                    .towns()
                    .iter()
                    .map(|t| (
                        t.x,
                        t.y,
                        t.culture,
                        w.town_name(t.id).unwrap(),
                        w.civilizations().population(t.id)
                    ))
                    .collect::<Vec<_>>()
            );
            let start = Instant::now();
            let mut arrivals = 0;
            let mut sea = 0;
            let initial = w.bestiary().individuals().len();
            for _ in 0..if side == 64 {
                240
            } else if side == 256 {
                8
            } else {
                24
            } {
                let last = w
                    .bestiary()
                    .individuals()
                    .map(|t| t.id)
                    .max()
                    .unwrap_or_default();
                j.advance(&mut w).unwrap();
                arrivals += w.bestiary().individuals().filter(|t| t.id > last).count();
                sea = sea.max(w.civilizations().voyages().len());
            }
            let living = w.bestiary().individuals().len();
            let losses = Kind::ALL
                .iter()
                .map(|k| w.bestiary().losses(*k) as usize)
                .sum::<usize>();
            eprintln!("WFA evolving {side} {id} ticks={} ms={} initial={initial} births={arrivals} deaths={losses} living={living} voyages_max={sea}",w.tick(),start.elapsed().as_millis());
            assert_eq!(initial + arrivals, losses + living);
            w.take_sound_events();
            resume(&w, &j);
        }
    }
}

// Run with --ignored --nocapture --test-threads=1. Use the actual installer,
// then advance the journal without player orders. Keep quiet harbors in the log.
#[test]
#[ignore = "serial survey of autonomous maritime contact"]
fn survey_forged_harbors() {
    use aetherbox::civilizations::{MaritimeKind, VoyagePurpose};
    for (flags, seed) in [
        (0x270a, 0),
        (0x270a, 3),
        (0x270a, 14),
        (0x270a, HIGH),
        (0x270e, 7),
        (0x270c, 1),
        (0x270b, 4),
        (0x270d, 9181),
    ] {
        let (mut w, mut j) = prepare(seed, flags, 64).unwrap();
        let ports = |w: &World| {
            w.civilizations()
                .towns()
                .iter()
                .filter(|t| t.residents > 0 && w.has_harbor(t.x, t.y))
                .count()
        };
        let opening = ports(&w);
        let (mut launched, mut delivered, mut returned, mut food) = (0, 0, 0, 0u32);
        let mut migrants = 0;
        let mut first = None;
        for tick in 1..=768 {
            j.advance(&mut w).unwrap();
            for e in w
                .civilizations()
                .maritime_events()
                .rev()
                .take_while(|e| e.tick == tick)
            {
                match e.kind {
                    MaritimeKind::Launched => {
                        launched += 1;
                        migrants += usize::from(e.purpose == VoyagePurpose::Migration);
                        first.get_or_insert((tick, e.origin, e.destination, e.purpose));
                    }
                    MaritimeKind::Delivered => {
                        assert_eq!(e.purpose, VoyagePurpose::Supply);
                        delivered += 1;
                        food += u32::from(e.cargo_food);
                    }
                    MaritimeKind::Returned => returned += 1,
                    _ => {}
                }
            }
            if first.is_some_and(|(t, ..)| tick == t) {
                w.take_sound_events();
                resume(&w, &j);
            }
        }
        eprintln!(
            "WFA maritime flags={flags:x} seed={seed} side=64 ticks={} ports={opening}->{} contacts={} launches={launched} migrations={migrants} deliveries={delivered} food={food} returns={returned} first={first:?}",
            w.tick(), ports(&w), w.civilizations().known_pairs()
        );
    }
}

#[test]
fn old_signal_rules_cannot_resume_through_a_disposable_cache() {
    let (w, j) = prepare(HIGH, 0x270a, 64).unwrap();
    let bytes = j.encode();
    let mut payload = capture_local_payload(&w, &j).unwrap();
    let at = 8 + bytes.len();
    assert_eq!(&payload[at..at + 4], b"WFG2");
    payload[at..at + 4].copy_from_slice(b"WFG1");
    // Simulate a previous writer with a valid frame checksum. Its optional
    // fast path must decline. A private anchor does not carry this stamp.
    let len = payload.len() - 4;
    let crc = eidolith::nexus::crc32_ieee(&payload[..len]);
    payload[len..].copy_from_slice(&crc.to_le_bytes());
    assert!(reopen_local_payload(&bytes, &payload, |_, _| true).is_err());
    let (_, replay) = Journal::reopen(&bytes).unwrap();
    assert!(replay.canonical_bytes().unwrap() == w.canonical_bytes().unwrap());
}
