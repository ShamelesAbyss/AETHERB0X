// SPDX-License-Identifier: Apache-2.0
//! Ephemeral little-endian snapshot for FamilyBook.java, never a save.
//! Each unique name crosses JNI once. The 2 MiB transfer guard still applies.
//! ABK3 expands the three town references to words only when a byte is
//! insufficient. A resident stays linked to their original hall after a move.
use super::Host;
use aetherbox::chronicle::TICKS_PER_YEAR;
use aetherbox::kinship::FamilyChange;
use std::collections::{BTreeMap, BTreeSet};

fn year(tick: u64) -> Option<u16> {
    u16::try_from(tick / TICKS_PER_YEAR + 1).ok()
}

fn string(out: &mut Vec<u8>, s: &str) -> Option<()> {
    out.push(u8::try_from(s.len()).ok()?);
    out.extend_from_slice(s.as_bytes());
    Some(())
}

pub(super) fn snapshot(host: &Host) -> Option<Vec<u8>> {
    encode(&host.world)
}

fn town_ref(out: &mut Vec<u8>, town: u32, wide: bool) -> Option<()> {
    if wide {
        out.extend_from_slice(&u16::try_from(town).ok()?.to_le_bytes());
    } else {
        out.push(u8::try_from(town).ok()?);
    }
    Some(())
}

fn encode(world: &aetherbox::World) -> Option<Vec<u8>> {
    let rows = world.families()?;
    let (omitted, history) = world.family_history()?;
    let towns = world.civilizations().towns();
    let names: BTreeSet<&str> = rows.iter().map(|p| p.name.as_str()).collect();
    let mut out = Vec::with_capacity(24 + rows.len() * 17 + history.len() * 14);
    let wide = towns.len() > u8::MAX as usize;
    out.extend_from_slice(if wide { b"ABK3" } else { b"ABK2" });
    out.extend_from_slice(&year(world.tick())?.to_le_bytes());
    out.extend_from_slice(&u16::try_from(names.len()).ok()?.to_le_bytes());
    out.extend_from_slice(&u16::try_from(towns.len()).ok()?.to_le_bytes());
    out.extend_from_slice(&u32::try_from(rows.len()).ok()?.to_le_bytes());
    let mut index = BTreeMap::new();
    for (i, name) in names.into_iter().enumerate() {
        string(&mut out, name)?;
        index.insert(name, i as u16);
    }
    for (i, t) in towns.iter().enumerate() {
        if t.id as usize != i + 1 {
            return None;
        }
        string(&mut out, &world.town_name(t.id)?)?;
    }
    for p in &rows {
        out.extend_from_slice(&p.id.to_le_bytes());
        out.extend_from_slice(&p.guardian.unwrap_or(0).to_le_bytes());
        out.extend_from_slice(&year(p.entered)?.to_le_bytes());
        let lost = if let Some(t) = p.lost { year(t)? } else { 0 };
        out.extend_from_slice(&lost.to_le_bytes());
        out.extend_from_slice(&index.get(p.name.as_str())?.to_le_bytes());
        town_ref(&mut out, p.origin, wide)?;
        town_ref(&mut out, p.home.unwrap_or(0), wide)?;
        out.push(u8::from(p.born) | (u8::from(p.leader) << 1));
    }
    out.extend_from_slice(&u32::try_from(world.tick()).ok()?.to_le_bytes());
    out.extend_from_slice(&omitted.to_le_bytes());
    out.extend_from_slice(&u16::try_from(history.len()).ok()?.to_le_bytes());
    for e in history {
        // The second ID is a resident for a birth or leadership change,
        // the source town for migration, and absent for loss.
        let (kind, subject, related) = match e.change {
            FamilyChange::Leadership { previous, next } => {
                (1, next.unwrap_or(0), previous.unwrap_or(0))
            }
            FamilyChange::Founded { resident, from } => (2, resident, from),
            FamilyChange::Landed { resident, from } => (3, resident, from),
            FamilyChange::Birth { resident, guardian } => (4, resident, guardian.unwrap_or(0)),
            FamilyChange::Loss { resident } => (5, resident, 0),
        };
        out.extend_from_slice(&u32::try_from(e.tick).ok()?.to_le_bytes());
        out.push(kind);
        town_ref(&mut out, e.town, wide)?;
        out.extend_from_slice(&subject.to_le_bytes());
        out.extend_from_slice(&related.to_le_bytes());
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::super::*;

    /// Optional cross-language proof. One native snapshot and an independent
    /// query result per history. Only test code can write these files.
    #[test]
    #[ignore = "provide AETHERBOX_PAIR and a fresh AETHERBOX_ATLAS_PROOF"]
    fn route_snapshots() {
        use std::{fs, io::Write, path::PathBuf};
        let src = PathBuf::from(std::env::var_os("AETHERBOX_PAIR").unwrap());
        let dst = PathBuf::from(std::env::var_os("AETHERBOX_ATLAS_PROOF").unwrap());
        fs::create_dir(&dst).unwrap();
        for name in ["three-generations", "continuous-expansion"] {
            let bytes = fs::read(src.join(format!("{name}.abj"))).unwrap();
            let (journal, world) = Journal::reopen(&bytes).unwrap();
            assert_eq!((world.seed(), world.tick()), (9181, 680));
            let snapshot = super::encode(&world).unwrap();
            let model = world.carried_customs().unwrap();
            assert_eq!(model.omitted_events, 0);
            let mut expected = Vec::new();
            for (root, line) in &model.traditions {
                for (id, town) in &line.towns {
                    let people = town
                        .living
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(",");
                    writeln!(
                        expected,
                        "{}|{}|{}|{}|{}|{}|{}|{}|{}",
                        root,
                        line.motif,
                        line.living_towns(),
                        line.deepest_living,
                        id,
                        town.taught,
                        town.local_learners,
                        town.last_exit.map_or(0, |e| e.tick),
                        people
                    )
                    .unwrap();
                }
            }
            assert_eq!(journal.encode(), bytes);
            fs::write(dst.join(format!("{name}.abk")), snapshot).unwrap();
            fs::write(dst.join(format!("{name}.txt")), expected).unwrap();
        }
    }

    #[test]
    fn kinship_first_light_three_generations_from_two_council_decisions() {
        let mut w =
            World::new_with_ruleset(9181, Preset::Watershed, 64, aetherbox::Ruleset::V020).unwrap();
        let mut j =
            Journal::new_with_ruleset(9181, Preset::Watershed, 64, aetherbox::Ruleset::V020)
                .unwrap();
        assert!(landfall::settle(&mut w, &mut j));
        for tick in 0..680 {
            if tick == 120 || tick == 640 {
                j.commit(&mut w, Command::SetCivicExpansion(tick == 640))
                    .unwrap();
            }
            j.advance(&mut w).unwrap();
        }
        let people = w.families().unwrap();
        let resident = |id| people.iter().find(|r| r.id == id).unwrap();
        assert_eq!((resident(6).origin, resident(6).home), (2, Some(4)));
        assert_eq!((resident(18).entered, resident(18).guardian), (96, Some(6)));
        assert_eq!(
            (resident(22).entered, resident(22).guardian),
            (680, Some(18))
        );
        assert!(resident(12).lost.is_some());
        use aetherbox::kinship::FamilyChange;
        let (omitted, history) = w.family_history().unwrap();
        assert_eq!(omitted, 0);
        let founding = history
            .iter()
            .find(|e| {
                e.town == 4
                    && e.change
                        == FamilyChange::Founded {
                            resident: 6,
                            from: 2,
                        }
            })
            .unwrap();
        assert!(history.iter().any(|e| e.town == 4
            && e.tick == founding.tick
            && e.change
                == FamilyChange::Leadership {
                    previous: None,
                    next: Some(6)
                }));
        assert!(history.iter().any(|e| e.tick == 680
            && e.town == 4
            && e.change
                == FamilyChange::Birth {
                    resident: 22,
                    guardian: Some(18)
                }));
        assert!(history.iter().any(|e| Some(e.tick) == resident(12).lost
            && e.change == FamilyChange::Loss { resident: 12 }));
        println!(
            "Founder at tick {}. {} household events",
            founding.tick,
            history.len()
        );
        let bytes = j.encode();
        let (reopened, replay) = Journal::reopen(&bytes).unwrap();
        assert_eq!(reopened.encode(), bytes);
        assert_eq!(replay.families(), Some(people));
        assert_eq!(w.family_history(), replay.family_history());
        assert!(w.canonical_bytes().unwrap() == replay.canonical_bytes().unwrap());
        let snapshot = super::encode(&replay).unwrap();
        assert_eq!(snapshot, super::encode(&w).unwrap());
        // Optional cross-language witness for FamilyBookTest. Only a fresh file
        // is allowed. The production snapshot never touches storage.
        if let Some(path) = std::env::var_os("AETHERBOX_FAMILY_FIXTURE") {
            use std::io::Write;
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)
                .unwrap()
                .write_all(&snapshot)
                .unwrap();
        }
    }

    #[test]
    fn kinship_first_light_snapshot_survives_reopen_and_follow() {
        unsafe {
            let save = |p| {
                let n = ab_android_save(p, ptr::null_mut(), 0);
                let mut data = vec![0; n];
                assert_eq!(ab_android_save(p, data.as_mut_ptr(), n), n);
                data
            };
            let read = |p| {
                let n = ab_android_prepare_export(p, 9);
                assert!((14..=2 * 1024 * 1024).contains(&n));
                let mut data = vec![0; n];
                assert_eq!(ab_android_take_export(p, data.as_mut_ptr(), n), n);
                assert_eq!(ab_android_take_export(p, data.as_mut_ptr(), n), 0);
                data
            };
            let p = ab_android_create(9181, 0x309, false);
            assert!(!p.is_null());
            for _ in 0..96 {
                assert_eq!(ab_android_action(p, 720, 1120, 0, 0., 0., 1.), 1);
            }
            let journal = save(p);
            let data = read(p);
            assert_eq!(&data[..4], b"ABK2");
            let word = |i| u16::from_le_bytes([data[i], data[i + 1]]) as usize;
            assert_eq!(word(4), 4);
            let count = u32::from_le_bytes(data[10..14].try_into().unwrap()) as usize;
            let mut offset = 14;
            for _ in 0..word(6) + word(8) {
                offset += 1 + usize::from(data[offset]);
            }
            let events = offset + 17 * count;
            assert_eq!(data.len(), events + 10 + 14 * word(events + 8));
            assert_eq!(&data[events..events + 4], &96u32.to_le_bytes());
            assert_eq!(&data[events + 4..events + 8], &[0; 4]);
            assert!(word(events + 8) > 3);
            assert_eq!(&data[events + 10..events + 16], &[0, 0, 0, 0, 1, 1]);
            let child = data[offset..events]
                .chunks_exact(17)
                .find(|r| r[16] & 1 != 0 && r[15] != 0 && r[4..8] != [0; 4])
                .expect("a living adopted child");
            let id = u32::from_le_bytes(child[..4].try_into().unwrap());
            assert_eq!(ab_android_action(p, 720, 1120, 12, 0., 0., -(id as f32)), 1);
            assert_eq!(save(p), journal);
            let q = ab_android_reopen(journal.as_ptr(), journal.len());
            assert!(!q.is_null());
            assert_eq!(read(q), data);
            assert_eq!(save(q), journal);
            ab_android_destroy(q);
            ab_android_destroy(p);
        }
    }
}
