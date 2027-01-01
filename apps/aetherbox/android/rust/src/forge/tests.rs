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
