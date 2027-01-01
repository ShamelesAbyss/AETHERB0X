// SPDX-License-Identifier: Apache-2.0
use super::*;
use crate::{
    civilizations::{Culture, Decree},
    journal::{Command, Journal},
    Preset,
};
use eidolith::entropy::EntropyMaterial;
use std::collections::BTreeSet;

fn plain(_: u16, _: u16) -> Option<EntropyCell> {
    Some(EntropyCell {
        material: EntropyMaterial::Soil,
        temp_d10: 180,
        ..Default::default()
    })
}

fn coast() -> World {
    let mut w = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
    assert_eq!(
        w.civilizations.found(Culture::Dawnfolk, 10, 10, plain),
        Some(1)
    );
    w
}

#[test]
fn a_live_province_stops_at_rivers_cliffs_and_lava() {
    let w = coast();
    let index = |x: usize| 10 * 64 + x;
    let open = survey_terrain(&w, plain);
    assert_eq!(open[index(13)].town, 1);
    assert_eq!(open[index(19)], Claim::default());
    for barrier in 0..5 {
        let m = survey_terrain(&w, |x, y| {
            let mut c = plain(x, y)?;
            if x == 11 {
                match barrier {
                    0 => c.water_mu = 160,
                    1 => c.elevation_cm = 230,
                    2 => c.lava_mu = 1,
                    3 => c.burning = true,
                    _ => c.ice_mu = 80,
                }
            }
            Some(c)
        });
        assert_eq!(m[index(10)].town, 1);
        assert_eq!(m[index(11)].maritime, barrier == 0);
        assert_eq!(m[index(12)], Claim::default());
    }
    let forest = survey_terrain(&w, |x, y| {
        Some(EntropyCell {
            vegetation_mu: 750,
            ..plain(x, y)?
        })
    });
    assert_eq!(forest[index(13)], Claim::default());
    let sea = survey_terrain(&w, |x, y| {
        Some(EntropyCell {
            water_mu: if x > 10 { 320 } else { 0 },
            ..plain(x, y)?
        })
    });
    assert!(sea[index(11)].maritime);
    assert_eq!(sea[index(13)], Claim::default());
}

#[test]
fn equal_reach_is_disputed_until_a_treaty_and_never_erases_the_halls() {
    let mut w = coast();
    assert_eq!(
        w.civilizations.found(Culture::Stonekin, 16, 10, plain),
        Some(2)
    );
    let contested = survey_terrain(&w, plain);
    assert!(contested[10 * 64 + 13].contested);
    assert_eq!(contested[10 * 64 + 13].town, 1);
    assert_eq!(contested[10 * 64 + 10].capital, 1);
    assert_eq!(contested[10 * 64 + 16].capital, 2);
    assert!(!may_build(&w, &contested, 1, 13, 10));
    w.decree(1, 2, Decree::Truce).unwrap();
    let peace = survey_terrain(&w, plain);
    assert!(peace.iter().all(|c| !c.contested));
    assert_eq!(peace[10 * 64 + 13].town, 1);
    assert_eq!(peace[10 * 64 + 14].town, 2);
}

#[test]
fn the_live_world_and_reopened_journal_have_identical_borders() {
    let mut w = World::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap();
    let mut journal = Journal::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap();
    assert!(survey(&w).iter().all(|&c| c == Claim::default()));
    for (culture, x, y) in [
        (Culture::Verdant, 31, 33),
        (Culture::Stonekin, 34, 29),
        (Culture::Emberborn, 28, 29),
        (Culture::Dawnfolk, 33, 23),
    ] {
        journal
            .commit(&mut w, Command::Found { culture, x, y })
            .unwrap();
    }
    let start = survey(&w);
    assert!(!may_build(&w, &start, 2, 31, 33));
    assert!(may_build(&w, &start, 1, 31, 33));
    assert!(!may_build(&w, &start, 0, 31, 33));
    assert!(!may_build(&w, &start[..4095], 1, 31, 33));
    assert!(!may_build(&w, &start, 1, 64, 33));
    for _ in 0..32 {
        journal.advance(&mut w).unwrap();
    }
    let bytes = w.canonical_bytes().unwrap();
    let record = journal.encode();
    let m = survey(&w);
    assert_eq!(m.len(), 4096);
    assert_ne!(start, m);
    for town in w.civilizations().towns().iter().filter(|t| t.residents > 0) {
        let c = m[usize::from(town.y) * 64 + usize::from(town.x)];
        assert_eq!((c.town, c.capital), (town.id, w.capital_of(town.id)));
    }
    assert_eq!(w.canonical_bytes().unwrap(), bytes);
    assert_eq!(journal.encode(), record);
    let (_, reopened) = Journal::reopen(&record).unwrap();
    assert_eq!(survey(&reopened), m);
}

#[test]
fn flags_stay_distinct_when_species_repeat() {
    let mut primary = BTreeSet::new();
    let mut secondary = BTreeSet::new();
    let mut emblems = BTreeSet::new();
    for capital in 1..=65536 {
        let h = heraldry(9181, capital);
        assert!(h.emblem < 16 && h.pattern < 8);
        assert!(primary.insert(h.primary) && secondary.insert(h.secondary));
        if capital <= 128 {
            assert!(emblems.insert((h.emblem, h.pattern)));
        }
    }
    assert_ne!(heraldry(9181, 1), heraldry(9182, 1));
}

#[test]
fn councils_preserve_open_approaches_and_respect_each_others_frontiers() {
    let mut w = World::new_dominion(9181, Preset::Watershed, 64, true, true).unwrap();
    let mut journal = Journal::new_dominion(9181, Preset::Watershed, 64, true, true).unwrap();
    for (culture, x, y) in [
        (Culture::Verdant, 31, 33),
        (Culture::Stonekin, 34, 29),
        // Six tiles from the previous hall is still allowed for players.
        (Culture::Emberborn, 28, 29),
        (Culture::Dawnfolk, 33, 23),
    ] {
        journal
            .commit(&mut w, Command::Found { culture, x, y })
            .unwrap();
    }
    assert!(!Plan::vacant(&w, 31, 33));
    let mut placed = BTreeSet::new();
    for tick in 1..=128 {
        let before = survey(&w);
        journal.advance(&mut w).unwrap();
        let civ = w.civilizations();
        let lots = civ.fields().iter().map(|f| (f.town, f.x, f.y)).chain(
            civ.buildings()
                .iter()
                .filter(|b| b.kind != CivicBuildingKind::Hall)
                .map(|b| (b.town, b.x, b.y)),
        );
        for (owner, x, y) in lots {
            if placed.insert((x, y)) {
                let c = before[usize::from(y) * 64 + usize::from(x)];
                assert!(
                    c.town == 0 || c.town == owner,
                    "{x},{y} foreign plot at tick {tick}"
                );
                assert!(!c.maritime && !c.contested);
                let hall = civ.towns()[owner as usize - 1];
                assert!(hall.x.abs_diff(x) + hall.y.abs_diff(y) >= 2);
            }
        }
        if tick < COUNCIL_TICKS {
            assert_eq!(civ.towns().len(), 4);
            assert_eq!(civ.expeditions().count(), 0);
        }
    }
    let civ = w.civilizations();
    assert!(civ.towns().len() > 4 && civ.workers().len() > 20);
    for (i, hall) in civ.towns().iter().enumerate().skip(4) {
        for other in &civ.towns()[..i] {
            assert!(hall.x.abs_diff(other.x) + hall.y.abs_diff(other.y) >= CHARTER_SPACING);
        }
    }
    assert!(civ.fields().len() >= 4 && civ.buildings().len() > civ.towns().len());
    assert!(
        civ.fields()
            .iter()
            .filter(|f| {
                let hall = civ.towns()[f.town as usize - 1];
                hall.x.abs_diff(f.x) + hall.y.abs_diff(f.y) >= 3
            })
            .count()
            * 2
            > civ.fields().len()
    );
    let (_, reopened) = Journal::reopen(&journal.encode()).unwrap();
    assert!(w.canonical_bytes().unwrap() == reopened.canonical_bytes().unwrap());
}

#[test]
fn previous_frontier_rules_do_not_require_a_dominion_survey() {
    let w = coast();
    assert!(Plan::new(&w).is_none());
    assert!(Plan::for_tick(&w, 8).is_none());
    assert!(Plan::vacant(&w, 10, 10));
}
