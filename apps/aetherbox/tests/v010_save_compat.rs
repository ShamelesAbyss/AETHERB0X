//! Verifies official v0.1.0 (commit 7971055a) save compatibility across
//! canonical bytes, Chronicle text, scene observation hash, and journal bytes
//! immediately after reopen (+0) and after +1 and +8 ticks.
use aetherbox::{journal::Journal, observatory};
use std::path::Path;

fn check_fixture(name: &str) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/v010")
        .join(name);
    let initial = std::fs::read(dir.join("journal.abj")).unwrap();
    let (mut j, mut w) = Journal::reopen(&initial).unwrap();

    let mut mismatches = Vec::new();
    for delta in [0usize, 1, 8] {
        let steps = if delta == 0 {
            0
        } else if delta == 1 {
            1
        } else {
            7
        };
        for _ in 0..steps {
            j.advance(&mut w).unwrap();
        }
        let exp_j = std::fs::read(dir.join(format!("journal_{delta}.abj"))).unwrap();
        let exp_c = std::fs::read(dir.join(format!("canonical_{delta}.bin"))).unwrap();
        let exp_chron = std::fs::read_to_string(dir.join(format!("chronicle_{delta}.txt"))).unwrap();
        let exp_scene =
            std::fs::read_to_string(dir.join(format!("scene_hash_{delta}.txt"))).unwrap();

        let got_j = j.encode();
        let got_c = w.canonical_bytes().unwrap();
        let got_chron = observatory::chronicle(&w);
        let got_scene = format!("{:016x}", observatory::scene(&w).observation_hash);

        if got_j != exp_j {
            mismatches.push(format!("{name} +{delta}: journal bytes differ (got {}B exp {}B)", got_j.len(), exp_j.len()));
        }
        if got_c != exp_c {
            mismatches.push(format!("{name} +{delta}: canonical bytes differ (got {}B exp {}B)", got_c.len(), exp_c.len()));
        }
        if got_chron != exp_chron {
            mismatches.push(format!("{name} +{delta}: chronicle differs (got {}B exp {}B)", got_chron.len(), exp_chron.len()));
        }
        if got_scene != exp_scene {
            mismatches.push(format!("{name} +{delta}: scene_hash differs (got {got_scene} exp {exp_scene})"));
        }
    }
    assert!(
        mismatches.is_empty(),
        "v0.1.0 compatibility failures:\n{}",
        mismatches.join("\n")
    );
}

#[test]
fn v010_harbor_pact_supply_matches_golden_0_1_8() {
    check_fixture("harbor_pact_supply");
}

#[test]
fn v010_rain_age_tick96_matches_golden_0_1_8() {
    check_fixture("rain_age_tick96");
}

#[test]
fn v010_siltweave_two_unit_matches_golden_0_1_8() {
    check_fixture("siltweave_two_unit");
}
