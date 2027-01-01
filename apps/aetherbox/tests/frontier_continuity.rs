// SPDX-License-Identifier: Apache-2.0
use aetherbox::{journal::Journal, Preset, World};

#[test]
fn peaceful_law_cannot_be_swapped_at_the_same_seed_and_tick() {
    let mut usual = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
    let mut quiet = World::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap();
    let mut j = Journal::new_peaceful_frontier(9181, Preset::Watershed, 64).unwrap();
    let mut k = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
    assert!(k.advance(&mut quiet).is_err());
    assert!(j.advance(&mut usual).is_err());
    assert_eq!((usual.tick(), quiet.tick()), (0, 0));
    j.advance(&mut quiet).unwrap();
    let raw = j.encode();
    let (_, copy) = Journal::reopen(&raw).unwrap();
    assert!(copy.civilizations().peaceful());
    assert_eq!(raw[15], 0xc1);
    assert_eq!(k.encode()[15], 0x81);
}

#[test]
#[ignore = "AETHERBOX_PREVIOUS_WORLDS lists read-only historical ABJ files"]
fn prior_worlds_advance_through_two_cold_reopens() {
    let paths = std::env::var_os("AETHERBOX_PREVIOUS_WORLDS").unwrap();
    let mut tested = 0;
    for path in std::env::split_paths(&paths) {
        let original = std::fs::read(&path).unwrap();
        let (mut j, mut world) = Journal::reopen(&original).unwrap();
        assert!(!world.is_frontier());
        assert_eq!(j.encode(), original);
        let start = world.tick();
        for _ in 0..2 {
            for _ in 0..4 {
                j.advance(&mut world).unwrap();
            }
            let encoded = j.encode();
            let (mut loaded, mut copy) = Journal::reopen(&encoded).unwrap();
            assert_eq!(loaded.encode(), encoded);
            assert_eq!(copy.canonical_bytes().unwrap(), world.canonical_bytes().unwrap());
            loaded.advance(&mut copy).unwrap();
            j.advance(&mut world).unwrap();
            assert_eq!(copy.canonical_bytes().unwrap(), world.canonical_bytes().unwrap());
            assert_eq!(loaded.encode(), j.encode());
        }
        assert_eq!(original, std::fs::read(&path).unwrap());
        println!("{} {} {} -> {}", path.file_name().unwrap().to_string_lossy(),
            std::str::from_utf8(&original[..4]).unwrap(), start, world.tick());
        tested += 1;
    }
    assert!(tested > 0);
}
