// SPDX-License-Identifier: Apache-2.0
//! Ephemeral little-endian snapshot for FamilyBook.java, never a save.
//! Each unique name crosses JNI once. The entire history fits in 2 MiB:
//! at most 98,340 17-byte records plus 5 × 12 × 12 names and 12 towns.
use super::Host;
use aetherbox::chronicle::TICKS_PER_YEAR;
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
    let rows = host.world.families()?;
    let towns = host.world.civilizations().towns();
    let names: BTreeSet<&str> = rows.iter().map(|p| p.name.as_str()).collect();
    let mut out = Vec::with_capacity(14 + rows.len() * 17);
    out.extend_from_slice(b"ABK1");
    out.extend_from_slice(&year(host.world.tick())?.to_le_bytes());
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
        string(&mut out, &host.world.town_name(t.id)?)?;
    }
    for p in &rows {
        out.extend_from_slice(&p.id.to_le_bytes());
        out.extend_from_slice(&p.guardian.unwrap_or(0).to_le_bytes());
        out.extend_from_slice(&year(p.entered)?.to_le_bytes());
        let lost = if let Some(t) = p.lost { year(t)? } else { 0 };
        out.extend_from_slice(&lost.to_le_bytes());
        out.extend_from_slice(&index.get(p.name.as_str())?.to_le_bytes());
        out.push(u8::try_from(p.origin).ok()?);
        out.push(u8::try_from(p.home.unwrap_or(0)).ok()?);
        out.push(u8::from(p.born) | (u8::from(p.leader) << 1));
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::super::*;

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
        let bytes = j.encode();
        let (reopened, replay) = Journal::reopen(&bytes).unwrap();
        assert_eq!(reopened.encode(), bytes);
        assert_eq!(replay.families(), Some(people));
        assert!(w.canonical_bytes().unwrap() == replay.canonical_bytes().unwrap());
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
            assert_eq!(&data[..4], b"ABK1");
            let word = |i| u16::from_le_bytes([data[i], data[i + 1]]) as usize;
            assert_eq!(word(4), 4);
            let count = u32::from_le_bytes(data[10..14].try_into().unwrap()) as usize;
            let mut offset = 14;
            for _ in 0..word(6) + word(8) {
                offset += 1 + usize::from(data[offset]);
            }
            assert_eq!(data.len(), offset + 17 * count);
            let child = data[offset..]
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
