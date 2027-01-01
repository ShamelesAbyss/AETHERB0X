use super::*;
use crate::{
    journal::{Command, Journal},
    Preset, Ruleset, World,
};
use std::time::Instant;

fn thaw_and_compare(c: &Civilizations) -> Civilizations {
    let start = Instant::now();
    let bytes = c.freeze_frontier().expect("encode private civic frame");
    let encode = start.elapsed();
    let start = Instant::now();
    let cold = Civilizations::thaw_frontier(&bytes)
        .unwrap_or_else(|| panic!("failed to thaw tick {}", c.tick));
    let decode = start.elapsed();
    assert_eq!(cold.frontier_binding(), c.frontier_binding());
    assert_eq!(cold.state_hash(), c.state_hash());
    assert_eq!(cold.flight.total_recorded(), c.flight.total_recorded());
    assert!(cold.civic_flight_history().eq(c.civic_flight_history()));
    assert_eq!(cold.workers, c.workers);
    assert_eq!(cold.migration.canonical(), c.migration.canonical());
    assert!(cold.freeze_frontier().unwrap() == bytes);
    eprintln!("civic tick={} towns={} workers={} freight={} expeditions={} armies={} ships={} carts={} bytes={} freeze_us={} thaw_us={}",
        c.tick,c.towns.len(),c.workers.len(),c.workers.iter().filter(|w|c.task(w.id).is_some_and(|t|t.units>0)).count(),
        c.expeditions().count(),c.campaigns().len(),c.voyages.len(),c.caravans().len(),bytes.len(),encode.as_micros(),decode.as_micros());
    cold
}

fn compare_continuation(data: &[u8], steps: usize) {
    let (mut j, mut w) = Journal::reopen(data).unwrap();
    let initial = w.canonical_bytes().unwrap();
    let mut c = thaw_and_compare(&w.civilizations);
    // Advance two otherwise identical worlds, restoring only the civic
    // subtree on the second branch. Compare full bytes, not just live totals.
    let (mut resumed, mut branch) = Journal::reopen(data).unwrap();
    std::mem::swap(&mut branch.civilizations, &mut c);
    assert!(branch.canonical_bytes().unwrap() == initial);
    for _ in 0..steps {
        j.advance(&mut w).unwrap();
        resumed.advance(&mut branch).unwrap();
        assert_eq!(j.encode(), resumed.encode());
        assert!(w.canonical_bytes().unwrap() == branch.canonical_bytes().unwrap());
        assert!(
            w.civilizations.freeze_frontier().unwrap()
                == branch.civilizations.freeze_frontier().unwrap()
        );
    }
}

#[test]
fn resident_jobs_homes_and_kinship_continue_exactly() {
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
    let mut debt = false;
    for tick in 0..=48 {
        let c = &w.civilizations;
        debt |= c
            .workers
            .iter()
            .any(|w| c.task(w.id).is_some_and(|t| t.units > 0));
        if matches!(tick, 0 | 8 | 16 | 24 | 32 | 40 | 48) {
            let c = thaw_and_compare(c);
            w.civilizations = c;
        }
        if tick < 48 {
            j.advance(&mut w).unwrap();
        }
    }
    assert!(debt);
    let (_, uninterrupted) = Journal::reopen(&j.encode()).unwrap();
    assert_eq!(w.families(), uninterrupted.families());
    assert!(w.civilizations.freeze_frontier() == uninterrupted.civilizations.freeze_frontier());
    assert!(w.canonical_bytes().unwrap() == uninterrupted.canonical_bytes().unwrap());
}

#[test]
fn malformed_or_legacy_frames_fail_closed() {
    assert!(Civilizations::new_with_ruleset(11, 64, Ruleset::V020)
        .freeze_frontier()
        .is_none());
    let w = World::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap();
    assert!(thaw_and_compare(&w.civilizations).peaceful());
    let original = w.civilizations.freeze_frontier().unwrap();
    for cut in 0..original.len() {
        assert!(Civilizations::thaw_frontier(&original[..cut]).is_none());
    }
    let mut bad = original.clone();
    bad[16] ^= 1;
    assert!(Civilizations::thaw_frontier(&bad).is_none());
    for offset in [0, 12, 22, 30, 42] {
        let mut body = original[..original.len() - 4].to_vec();
        body[offset..offset + 4].fill(255);
        crc32_ieee(&body).put(&mut body);
        assert!(Civilizations::thaw_frontier(&body).is_none());
    }
    let mut trailing = original[..original.len() - 4].to_vec();
    trailing.push(0);
    crc32_ieee(&trailing).put(&mut trailing);
    assert!(Civilizations::thaw_frontier(&trailing).is_none());
}

#[test]
#[ignore = "set AETHERBOX_CIVIC_SAMPLES to the pinned Android host journal directory"]
fn android_worlds_with_traffic_conflict_and_population_over_four_thousand() {
    let dir = std::path::PathBuf::from(std::env::var_os("AETHERBOX_CIVIC_SAMPLES").unwrap());
    for (name, n) in [
        ("9181-expeditions-80", 8),
        ("9181-voyage-304", 3),
        ("9181-battle-171", 12),
        ("31-occupation-172", 4),
        ("9181-cold-1280", 3),
    ] {
        eprintln!("checking {name}");
        compare_continuation(&std::fs::read(dir.join(format!("{name}.abj"))).unwrap(), n);
    }
}
