//! Optional host regression on the original Android Rust 9181 ABJF. The
//! baseline tables predate the allocation and per-tick digest optimizations.
//! Time only simulation on the owning thread, excluding checkpoint checks.
use aetherbox::{
    journal::Journal,
    local_checkpoint_payload::{capture_local_payload, reopen_local_payload},
};
use std::time::{Duration, Instant};

#[test]
#[ignore = "set AETHERBOX_DEVELOPED_ABJF to the archived 9181 tick-1280 journal"]
fn replay_and_continue_match_pre_optimization_owners() {
    let data = std::fs::read(std::env::var_os("AETHERBOX_DEVELOPED_ABJF").unwrap()).unwrap();
    let start = Instant::now();
    let (mut journal, mut live) = Journal::reopen(&data).unwrap();
    let replay = start.elapsed();
    assert_eq!(journal.encode(), data);
    let mut simulation = Duration::ZERO;
    for (tick, workers, civic_hash, checkpoint_crc) in [
        (1280, 4119, 0x1e00d886d4706155, 0xade3d610u32),
        (1312, 4105, 0xa957c3da7d42fc40, 0x1f11ae20),
        (1344, 4108, 0x28f0d62f6e0b45db, 0xe4091163),
        (1376, 4112, 0xf805c786c21ceadf, 0x2badcab4),
        (1408, 4104, 0xb6e86bb77603cb5b, 0x9dea4d1d),
    ] {
        assert_eq!(live.tick(), tick);
        assert_eq!(live.civilizations().workers().len(), workers);
        assert_eq!(live.civilizations().state_hash(), civic_hash);
        live.take_sound_events();
        let portable = journal.encode();
        let checkpoint = capture_local_payload(&live, &journal).unwrap();
        assert!(
            checkpoint.ends_with(&checkpoint_crc.to_le_bytes()),
            "AFP1 tick {tick}"
        );
        println!("tick={tick} workers={workers} bytes={} civic={civic_hash:016x} checksum={checkpoint_crc:08x}", checkpoint.len());
        if tick == 1408 {
            break;
        }
        let (mut restored, mut cold) = reopen_local_payload(&portable, &checkpoint, |j, c| {
            j == portable && c == checkpoint
        })
        .unwrap();
        let start = Instant::now();
        for _ in 0..32 {
            journal.advance(&mut live).unwrap();
        }
        simulation += start.elapsed();
        for _ in 0..32 {
            restored.advance(&mut cold).unwrap();
        }
        live.take_sound_events();
        cold.take_sound_events();
        assert!(
            capture_local_payload(&live, &journal).unwrap()
                == capture_local_payload(&cold, &restored).unwrap()
        );
    }
    println!(
        "replay_us={} step_mean_us={}",
        replay.as_micros(),
        simulation.as_micros() / 128
    );
}
