use aetherbox::{
    journal::{Command, Journal, JournalError, Receipt},
    presentation::{Tap, WorldUi},
    view::Camera,
    Preset, Ruleset, Tool, World,
};
use std::time::Instant;

/// A real wide-world replay exercise, not a header-only budget check.
/// Deliberately modest world and history: no sustained performance claim.
#[test]
#[ignore = "long host qualification: cd apps/aetherbox && cargo test --test wide_v020_replay_cap -- --ignored --nocapture"]
pub(crate) fn wide_v020_reaches_real_replay_ceiling_and_keeps_world_readable() {
    const SIDE: u16 = 128;
    const SEED: u64 = 4507;
    const PRESET: Preset = Preset::BoxWorld;
    const LAST: u64 = 4096;
    let started = Instant::now();
    let mut j = Journal::new_with_ruleset(SEED, PRESET, SIDE, Ruleset::V020).unwrap();
    let mut w = World::new_with_ruleset(SEED, PRESET, SIDE, Ruleset::V020).unwrap();
    assert_eq!(j.replay_ticks_remaining(), LAST);
    let tile = |x, y, tool| Command::Terrain { x, y, tool };
    for expected in 0..LAST - 1 {
        if matches!(expected, 0 | 2048) {
            assert_eq!(
                j.commit(&mut w, tile(64, 64, Tool::Raise)).unwrap(),
                Receipt::Terrain
            );
        }
        j.advance(&mut w).unwrap();
        if w.tick() % 1024 == 0 {
            eprintln!(
                "actual authoritative tick {}, host {:?}",
                w.tick(),
                started.elapsed()
            );
        }
    }
    assert_eq!(w.tick(), LAST - 1);
    assert_eq!(j.replay_ticks_remaining(), 1);
    assert_eq!(
        j.commit(&mut w, tile(SIDE - 1, SIDE - 1, Tool::Raise))
            .unwrap(),
        Receipt::Terrain
    );
    let before = j.encode();
    assert_eq!(&before[..4], b"ABJ8");
    assert_eq!(before[15], 1);
    let expected_before = w.canonical_bytes().unwrap();
    eprintln!("live 4095 + edit host cume {:?}", started.elapsed());
    let first_cold = Instant::now();
    let (mut cold_j, mut cold_w) = Journal::reopen(&before).unwrap();
    eprintln!("native cold reopen at 4095 host {:?}", first_cold.elapsed());
    assert_eq!(cold_w.ruleset(), Ruleset::V020);
    assert_eq!(cold_w.side(), SIDE);
    assert_eq!(cold_w.tick(), LAST - 1);
    assert_eq!(cold_j.replay_ticks_remaining(), 1);
    assert_eq!(cold_w.canonical_bytes().unwrap(), expected_before);
    assert_eq!(cold_j.encode(), before);

    j.advance(&mut w).unwrap();
    cold_j.advance(&mut cold_w).unwrap();
    let capped = j.encode();
    let expected_capped = w.canonical_bytes().unwrap();
    assert_eq!(w.tick(), LAST);
    assert_eq!(cold_w.tick(), LAST);
    assert_eq!(cold_j.replay_ticks_remaining(), 0);
    assert_eq!(cold_w.canonical_bytes().unwrap(), expected_capped);
    assert_eq!(cold_j.encode(), capped);
    assert!(matches!(
        cold_j.advance(&mut cold_w),
        Err(JournalError::Limit)
    ));
    assert_eq!(cold_j.encode(), capped);
    assert_eq!(cold_w.canonical_bytes().unwrap(), expected_capped);

    let final_cold = Instant::now();
    let (mut saved_j, mut saved_w) = Journal::reopen(&capped).unwrap();
    eprintln!("native cold reopen at 4096 host {:?}", final_cold.elapsed());
    assert_eq!(saved_j.encode(), capped);
    assert_eq!(saved_j.replay_ticks_remaining(), 0);
    assert_eq!(saved_w.canonical_bytes().unwrap(), expected_capped);
    let mut ui = WorldUi::default();
    let pane = [640, 720];
    let camera = Camera::fit(SIDE, pane);
    let point = [322.5, 362.5]; // 640 / 128 = 5px tiles; pane top padding is 40px.
    assert_eq!(
        ui.tap(&mut saved_w, &mut saved_j, camera, pane, point)
            .unwrap(),
        Tap::Inspected(64, 64)
    );
    assert_eq!(saved_j.encode(), capped);
    assert_eq!(saved_w.canonical_bytes().unwrap(), expected_capped);
    if let Some(dir) = std::env::var_os("AETHERBOX_WIDE_FIXTURE_DIR") {
        let dir = std::path::Path::new(&dir);
        std::fs::write(dir.join("native-wide-tick4095.abj"), before).unwrap();
        std::fs::write(dir.join("native-wide-tick4096.abj"), capped).unwrap();
    }
    eprintln!("real wide cap scenario total host {:?}", started.elapsed());
}
