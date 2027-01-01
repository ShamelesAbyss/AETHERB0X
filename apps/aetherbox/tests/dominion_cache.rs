// SPDX-License-Identifier: Apache-2.0
//! The complete portable record can recover an obsolete disposable cache.
//! A private rolling anchor is authoritative and must never be discarded.
use aetherbox::{
    civilizations::Culture,
    journal::{Command, Journal},
    local_checkpoint_payload::{capture_local_payload, reopen_local_payload, LocalPayloadError},
    Preset, World,
};
use eidolith::nexus::crc32_ieee;

fn start(law: Option<bool>, peaceful: bool) -> (Journal, World) {
    let (mut j, mut w) = match law {
        Some(independent) => (
            Journal::new_dominion(9181, Preset::Watershed, 64, peaceful, independent).unwrap(),
            World::new_dominion(9181, Preset::Watershed, 64, peaceful, independent).unwrap(),
        ),
        None if peaceful => (
            Journal::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap(),
            World::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap(),
        ),
        None => (
            Journal::new_frontier(9181, Preset::Watershed, 64).unwrap(),
            World::new_frontier(9181, Preset::Watershed, 64).unwrap(),
        ),
    };
    j.commit(
        &mut w,
        Command::Found {
            culture: Culture::Verdant,
            x: 31,
            y: 33,
        },
    )
    .unwrap();
    for _ in 0..16 {
        j.advance(&mut w).unwrap();
    }
    w.take_sound_events();
    (j, w)
}

#[test]
fn only_optional_dominion_frames_require_current_rules_before_restoring_any_owner() {
    for peace in [true, false] {
        for independent in [true, false] {
            let (j, w) = start(Some(independent), peace);
            let portable = j.encode();
            let cache = capture_local_payload(&w, &j).unwrap();
            let at = 8 + portable.len();
            assert_eq!(&cache[..4], b"AFP1");
            assert_eq!(&cache[8..at], portable);
            assert_eq!(&cache[at..at + 4], b"DOM1");
            // Reconstruct the previous frame layout and an unknown future
            // revision. Both carry valid checksums and pass host admission.
            for tag in [b"".as_slice(), b"DOM2".as_slice()] {
                let mut old = cache[..at].to_vec();
                old.extend_from_slice(tag);
                old.extend_from_slice(&cache[at + 4..cache.len() - 4]);
                old.extend_from_slice(&crc32_ieee(&old).to_le_bytes());
                assert!(matches!(
                    reopen_local_payload(&portable, &old, |_, _| false),
                    Err(LocalPayloadError::Unauthenticated)
                ));
                assert!(matches!(
                    reopen_local_payload(&portable, &old, |b, p| b == portable && p == old),
                    Err(LocalPayloadError::Frame)
                ));
            }
            let (mut replay, mut cold) = Journal::reopen(&portable).unwrap();
            assert_eq!(portable, replay.encode());
            let replacement = capture_local_payload(&cold, &replay).unwrap();
            assert_eq!(cache, replacement);
            let (mut live, mut warm) = reopen_local_payload(&portable, &replacement, |b, p| {
                b == portable && p == replacement
            })
            .unwrap();
            for _ in 0..4 {
                replay.advance(&mut cold).unwrap();
                live.advance(&mut warm).unwrap();
            }
            assert!(cold.canonical_bytes().unwrap() == warm.canonical_bytes().unwrap());
            assert_eq!(live.encode(), replay.encode());
        }
    }
}

#[test]
fn earlier_frontier_caches_and_authoritative_rolling_anchors_keep_their_layout() {
    for (law, peace) in [
        (None, false),
        (None, true),
        (Some(true), false),
        (Some(false), true),
    ] {
        let (j, w) = start(law, peace);
        if law.is_none() {
            let data = j.encode();
            let cache = capture_local_payload(&w, &j).unwrap();
            let pos = 8 + data.len();
            assert_ne!(&cache[pos..pos + 4], b"DOM1");
            let (_, loaded) =
                reopen_local_payload(&data, &cache, |b, p| b == data && p == cache).unwrap();
            assert!(w.canonical_bytes().unwrap() == loaded.canonical_bytes().unwrap());
        }
        let mut private = j.new_rolling_copy(&w).unwrap();
        let (base, _) = private.rolling_parts().unwrap();
        let len = u32::from_le_bytes(base[4..8].try_into().unwrap()) as usize;
        assert_eq!(&base[8..12], b"AFB1");
        assert_ne!(&base[8 + len..12 + len], b"DOM1");
        let mut original = w;
        for _ in 0..4 {
            private.advance(&mut original).unwrap();
        }
        let frame = private.encode_rolling().unwrap();
        assert!(Journal::reopen_rolling(&frame, |_| false).is_err());
        let (_, loaded) = Journal::reopen_rolling(&frame, |v| v == frame).unwrap();
        assert!(original.canonical_bytes().unwrap() == loaded.canonical_bytes().unwrap());
    }
}
