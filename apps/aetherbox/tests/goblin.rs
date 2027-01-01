// SPDX-License-Identifier: Apache-2.0
//! Goblin founding, ordinary settlement and exact continuation in Dominion.
use aetherbox::{
    civilizations::Culture,
    industry::CraftReceipt,
    journal::{Command, Journal},
    lineage::Lineage,
    local_checkpoint_payload::{capture_local_payload, reopen_local_payload},
    presentation::scene_overlays,
    studio::{StudioAtlas, StudioFrame as F},
    Preset, World,
};
use eidolith::nexus::crc32_ieee;

fn fresh(independent: bool) -> (Journal, World) {
    (
        Journal::new_dominion(9181, Preset::Watershed, 64, true, independent).unwrap(),
        World::new_dominion(9181, Preset::Watershed, 64, true, independent).unwrap(),
    )
}

const FOUND: Command = Command::Found {
    culture: Culture::Rivetkin,
    x: 31,
    y: 33,
};
const CHARTER: Command = Command::SendSettlers {
    culture: Culture::Rivetkin,
    x: 31,
    y: 33,
};

#[test]
fn only_dominion_accepts_rivetkin_and_uplift_stays_reserved() {
    assert_eq!(Culture::Mycelial as u8, 4);
    assert_eq!(Culture::Rivetkin as u8, 5);
    for (i, c) in Culture::ALL.into_iter().enumerate() {
        assert_eq!(i, c as usize);
    }
    for command in [FOUND, CHARTER] {
        let mut w = World::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap();
        let mut j = Journal::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap();
        let before = w.canonical_bytes().unwrap();
        assert!(j.commit(&mut w, command).is_err());
        assert!(before == w.canonical_bytes().unwrap());
        assert_eq!(w.founding_cultures(), Culture::ALL);
        let (mut j, mut w) = fresh(false);
        assert_eq!(w.founding_cultures(), Culture::DOMINION);
        j.commit(&mut w, command).unwrap();
        let bytes = j.encode();
        const CULTURE: usize = 28 + 13;
        assert_eq!(bytes[CULTURE], 5);
        for (offset, byte) in [(15, 0xc1), (CULTURE, 4), (CULTURE, 6), (CULTURE, 255)] {
            let mut bad = bytes.clone();
            bad[offset] = byte;
            let end = bad.len() - 4;
            let crc = crc32_ieee(&bad[..end]);
            bad[end..].copy_from_slice(&crc.to_le_bytes());
            assert!(Journal::reopen(&bad).is_err());
        }
    }
}

#[test]
fn new_people_keep_ancestry_workshops_dwellings_and_government() {
    let (mut j, mut w) = fresh(true);
    j.commit(&mut w, FOUND).unwrap();
    assert_eq!(w.lineage(1), Some(Lineage::Goblin));
    assert!(w.town_name(1).unwrap().starts_with("Brass"));
    assert_eq!(w.founding_house(1), Some(1));
    // Preserve the original seed and let the paid expeditions continue
    // through the first successful handoff at tick 256.
    for _ in 0..288 {
        j.advance(&mut w).unwrap();
    }
    let civ = w.civilizations();
    assert!(civ.towns().len() > 1);
    assert!(civ.workers().len() > 5);
    assert!(civ.buildings().len() > civ.towns().len());
    for t in civ.towns() {
        assert_eq!(t.culture, Culture::Rivetkin);
        assert_eq!(w.founding_house(t.id), Some(1));
    }
    for a in civ.workers() {
        assert_eq!(w.lineage(a.id), Some(Lineage::Goblin));
        if a.id > 5 {
            assert!(w.descent(a.id).unwrap().parent.is_some());
        }
    }
    for r in w.craft_receipts() {
        assert_eq!(r.culture, Culture::Rivetkin);
        assert_eq!(CraftReceipt::decode(&r.encode()), Some(*r));
    }
    let frames = scene_overlays(&w);
    assert!(frames
        .iter()
        .any(|q| matches!(q.frame, F::RivetCitizen | F::RivetStride)));
    assert!(frames.iter().any(|q| matches!(
        q.frame,
        F::RivetHall | F::RivetCottage | F::RivetLoft | F::RivetLodge
    )));
    let bytes = j.encode();
    let payload = capture_local_payload(&w, &j).unwrap();
    let (mut j2, mut restored) =
        reopen_local_payload(&bytes, &payload, |b, p| b == bytes && p == payload).unwrap();
    let (mut j3, mut cold) = Journal::reopen(&bytes).unwrap();
    assert!(j3.encode() == bytes);
    for _ in 0..12 {
        j.advance(&mut w).unwrap();
        j2.advance(&mut restored).unwrap();
        j3.advance(&mut cold).unwrap();
    }
    assert!(w.canonical_bytes().unwrap() == restored.canonical_bytes().unwrap());
    assert!(w.canonical_bytes().unwrap() == cold.canonical_bytes().unwrap());
}

#[test]
fn charter_restores_in_transit_and_establishes_a_goblin_house() {
    let (mut j, mut w) = fresh(false);
    j.commit(&mut w, CHARTER).unwrap();
    j.advance(&mut w).unwrap();
    assert_eq!(
        w.settlers().unwrap().parties()[0].culture(),
        Culture::Rivetkin
    );
    let rolling = j.new_rolling_copy(&w).unwrap().encode_rolling().unwrap();
    let (mut j2, mut restored) = Journal::reopen_rolling(&rolling, |r| r == rolling).unwrap();
    for _ in 0..16 {
        j.advance(&mut w).unwrap();
        j2.advance(&mut restored).unwrap();
    }
    assert_eq!(w.town_lineage(1), Some(Lineage::Goblin));
    assert!(w.canonical_bytes().unwrap() == restored.canonical_bytes().unwrap());
}

#[test]
fn appended_atlas_cells_leave_all_earlier_pixel_addresses_intact() {
    let atlas = StudioAtlas::bake(9181).unwrap();
    atlas.validate().unwrap();
    assert!(atlas.image.width <= 1024 && atlas.image.height <= 1024);
    for (i, frame) in F::ALL.into_iter().enumerate() {
        let (col, row) = if i < F::Bank1 as usize {
            (i % 6, i / 6)
        } else if i < F::RivetHall as usize {
            (6, i - F::Bank1 as usize)
        } else {
            (7, i - F::RivetHall as usize)
        };
        assert_eq!(atlas.rect(frame), [col * 36 + 2, row * 36 + 2, 32, 32]);
    }
}
