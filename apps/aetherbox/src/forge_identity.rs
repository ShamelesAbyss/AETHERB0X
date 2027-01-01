//! Durable recipe IDs and founding laws must agree across each owner.
use super::*;
use crate::{
    local_checkpoint_payload::{capture_local_payload, reopen_local_payload},
    Ruleset,
};

const SEED: u64 = 0xabc0_7500_0000_11ef;
const SIDE: u16 = 64;

#[test]
fn forge_identity_rejects_non_dominion_construction_and_wire_headers() {
    for &p in &PRESETS[7..] {
        assert!(World::new(SEED, p, SIDE).is_err());
        assert!(Journal::new(SEED, p, SIDE).is_err());
        assert!(World::new_with_ruleset(SEED, p, SIDE, Ruleset::V020).is_err());
        assert!(Journal::new_with_ruleset(SEED, p, SIDE, Ruleset::V020).is_err());
        assert!(World::new_frontier(SEED, p, SIDE).is_err());
        assert!(Journal::new_frontier(SEED, p, SIDE).is_err());
        assert!(World::new_peaceful_frontier(SEED, p, SIDE).is_err());
        assert!(Journal::new_peaceful_frontier(SEED, p, SIDE).is_err());
        for j in [
            Journal::new(SEED, Preset::Watershed, SIDE).unwrap(),
            Journal::new_with_ruleset(SEED, Preset::Watershed, SIDE, Ruleset::V020).unwrap(),
            Journal::new_frontier(SEED, Preset::Watershed, SIDE).unwrap(),
            Journal::new_peaceful_frontier(SEED, Preset::Watershed, SIDE).unwrap(),
        ] {
            let mut bytes = j.encode();
            assert_eq!(bytes[14], 6);
            assert!(Journal::describe(&bytes).is_ok());
            bytes[14] = p as u8;
            let crc = crc32_ieee(&bytes[..HEADER]);
            bytes[HEADER..].copy_from_slice(&crc.to_le_bytes());
            assert!(matches!(
                Journal::reopen(&bytes),
                Err(JournalError::Envelope)
            ));
        }
    }
}

#[test]
fn forge_identity_preserves_recipe_and_all_four_founding_laws() {
    for (id, &preset) in PRESETS.iter().enumerate().skip(7) {
        for peaceful in [false, true] {
            for independent in [false, true] {
                let j = Journal::new_dominion(SEED, preset, SIDE, peaceful, independent).unwrap();
                let abj = j.encode();
                assert_eq!(&abj[..4], b"ABJF");
                assert_eq!(abj[14], id as u8);
                assert_eq!(
                    abj[15],
                    crate::lineage::frontier_flags(peaceful, Some(independent))
                );
                let (opened, world) = Journal::reopen(&abj).unwrap();
                assert_eq!(opened.encode(), abj);
                assert_eq!(world.canonical_bytes().unwrap()[14], id as u8);
                assert_eq!(world.civilizations().dominion_law(), Some(independent));
                assert_eq!(world.civilizations().peaceful(), peaceful);
                let rolling = opened.new_rolling_copy(&world).unwrap_or_else(|err| {
                    panic!("rolling {preset:?}, flags {:02x}: {err:?}", abj[15])
                });
                let (base, tail) = rolling.rolling_parts().unwrap();
                assert_eq!(&base[12..24], &abj[4..16]);
                assert_eq!(&tail[4..16], &abj[4..16]);
            }
        }
    }
}

#[test]
fn forge_identity_reopens_wildlife_beyond_the_legacy_limit_and_compacts_a_tail() {
    let preset = Preset::RiverKingdoms;
    let mut w = World::new_dominion(SEED, preset, SIDE, true, false).unwrap();
    let mut j = Journal::new_dominion(SEED, preset, SIDE, true, false).unwrap();
    // Real commands on generated ground. Include enough actors to catch a
    // fallback to the legacy 96-creature decoder even after a few losses.
    for i in 0..SIDE * SIDE {
        let (x, y) = (i % SIDE, i / SIDE);
        let tile = w.cell(x, y).unwrap();
        if let Some(kind) = Kind::ALL.into_iter().find(|k| k.suitable(tile)) {
            j.commit(&mut w, Command::Spawn { x, y, kind }).unwrap();
        }
        if w.bestiary().individuals().len() == 160 {
            break;
        }
    }
    j.advance(&mut w).unwrap();
    w.take_sound_events();
    assert!(w.bestiary().individuals().len() > crate::bestiary::MAX_INDIVIDUALS);
    let abj = j.encode();
    let cache = capture_local_payload(&w, &j).unwrap();
    assert!(reopen_local_payload(&abj, &cache, |_, _| false).is_err());
    let (mut cached, mut warm) =
        reopen_local_payload(&abj, &cache, |a, c| a == abj && c == cache).unwrap();
    let (mut replay, mut cold) = Journal::reopen(&abj).unwrap();
    let mut rolling = j.new_rolling_copy(&w).unwrap();
    assert!(rolling.encode().is_empty());
    for _ in 0..=rollover::MAX_TAIL_TICKS {
        rolling.advance(&mut w).unwrap();
        replay.advance(&mut cold).unwrap();
        cached.advance(&mut warm).unwrap();
    }
    assert!(w.canonical_bytes().unwrap() == cold.canonical_bytes().unwrap());
    assert!(w.canonical_bytes().unwrap() == warm.canonical_bytes().unwrap());
    let bytes = rolling.encode_rolling().unwrap();
    assert!(Journal::reopen_rolling(&bytes, |_| false).is_err());
    let (mut resumed, mut live) = Journal::reopen_rolling(&bytes, |b| b == bytes).unwrap();
    assert!(live.canonical_bytes().unwrap() == w.canonical_bytes().unwrap());
    resumed.advance(&mut live).unwrap();
    replay.advance(&mut cold).unwrap();
    assert!(live.canonical_bytes().unwrap() == cold.canonical_bytes().unwrap());
}

#[test]
fn forge_identity_only_new_recipes_can_restore_large_founding_halls() {
    use crate::civilizations::Civilizations;
    let seed = 13_762_283_057_876_645_407;
    let p = Preset::ShatteredSeas;
    for party in [6, 7] {
        let mut w = World::new_dominion(seed, p, SIDE, false, true).unwrap();
        let mut j = Journal::new_dominion(seed, p, SIDE, false, true).unwrap();
        let site = (0..SIDE * SIDE).find(|i| {
            let (x, y) = (i % SIDE, i / SIDE);
            w.founding_band(x, y) == party
                && j.commit(
                    &mut w,
                    Command::Found {
                        x,
                        y,
                        culture: Culture::Dawnfolk,
                    },
                )
                .is_ok()
        });
        assert!(site.is_some(), "no hall for {party} people");
        assert_eq!(w.civilizations().workers().len(), party);
        w.take_sound_events();
        let civic = w.civilizations().freeze_frontier().unwrap();
        assert!(Civilizations::thaw_frontier_for_world(&civic, false).is_none());
        let bytes = j.encode();
        let cache = capture_local_payload(&w, &j).unwrap();
        let (_, warm) =
            reopen_local_payload(&bytes, &cache, |a, c| a == bytes && c == cache).unwrap();
        assert!(w.canonical_bytes().unwrap() == warm.canonical_bytes().unwrap());
        assert_eq!(w.families(), warm.families());
        let roll = j.new_rolling_copy(&w).unwrap().encode_rolling().unwrap();
        let (mut r, mut after) = Journal::reopen_rolling(&roll, |b| b == roll).unwrap();
        for _ in 0..3 {
            r.advance(&mut after).unwrap();
            j.advance(&mut w).unwrap();
        }
        assert!(after.canonical_bytes().unwrap() == w.canonical_bytes().unwrap());
    }
}

#[test]
fn forge_identity_lava_at_a_full_tail_can_roll_before_the_first_cooling_step() {
    let pour = Command::Terrain {
        x: 12,
        y: 7,
        tool: Tool::Lava,
    };
    let p = Preset::BlankCanvas;
    let mut w = World::new_dominion(SEED, p, SIDE, false, true).unwrap();
    let mut j = Journal::new_dominion(SEED, p, SIDE, false, true).unwrap();
    let mut rolling = j.new_rolling_copy(&w).unwrap();
    let (_, mut portable) = Journal::reopen(&j.encode()).unwrap();
    for _ in 0..rollover::MAX_TAIL_TICKS {
        rolling.advance(&mut w).unwrap();
        j.advance(&mut portable).unwrap();
    }
    rolling.commit(&mut w, pour).unwrap();
    j.commit(&mut portable, pour).unwrap();
    assert_eq!(w.cell(12, 7).unwrap().temp_d10, 8_000);
    let live = w.canonical_bytes().unwrap();
    let abj = j.encode();
    let cache = capture_local_payload(&portable, &j).unwrap();
    let (_, warm) = reopen_local_payload(&abj, &cache, |a, c| a == abj && c == cache).unwrap();
    assert!(live == warm.canonical_bytes().unwrap());
    let (mut replay, mut cold) = Journal::reopen(&abj).unwrap();
    assert!(live == cold.canonical_bytes().unwrap());
    rolling.advance(&mut w).unwrap();
    replay.advance(&mut cold).unwrap();
    let roll = rolling.encode_rolling().unwrap();
    let (_, restored) = Journal::reopen_rolling(&roll, |b| b == roll).unwrap();
    assert!(restored.canonical_bytes().unwrap() == cold.canonical_bytes().unwrap());

    let mut old = World::new_dominion(SEED, Preset::Watershed, SIDE, false, true).unwrap();
    let mut journal = Journal::new_dominion(SEED, Preset::Watershed, SIDE, false, true).unwrap();
    journal.commit(&mut old, pour).unwrap();
    let (_, replay) = Journal::reopen(&journal.encode()).unwrap();
    assert_eq!(replay.cell(12, 7).unwrap().temp_d10, 11_000);
    assert!(replay.canonical_bytes().unwrap() == old.canonical_bytes().unwrap());
}
