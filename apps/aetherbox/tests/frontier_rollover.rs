//! AFR1 is an app-private format. The in-memory test authenticator compares
//! the exact pair issued by the test owner. No signing keys or file-picker input.
use aetherbox::{
    civilizations::Culture,
    journal::{rollover, Command, Journal, MAX_COMMANDS, MAX_TICK},
    local_checkpoint_payload::{capture_local_payload, reopen_local_payload},
    Preset, Tool, World,
};
use std::{
    io::{Read, Write},
    process::{Command as Process, Stdio},
    sync::Arc,
    time::Instant,
};

fn issue(j: &mut Journal, w: &mut World, tool: Tool) {
    j.commit(w, Command::Terrain { x: 30, y: 29, tool })
        .unwrap();
}

fn founding() -> (Journal, World) {
    let mut j = Journal::new_frontier(9181, Preset::Watershed, 64).unwrap();
    let mut w = World::new_frontier(9181, Preset::Watershed, 64).unwrap();
    for (culture, x, y) in [
        (Culture::Verdant, 31, 33),
        (Culture::Stonekin, 34, 29),
        (Culture::Emberborn, 28, 29),
        (Culture::Dawnfolk, 33, 23),
    ] {
        j.commit(&mut w, Command::Found { culture, x, y }).unwrap();
    }
    for _ in 0..80 {
        j.advance(&mut w).unwrap();
    }
    w.take_sound_events();
    (j, w)
}

fn continue_play(j: &mut Journal, w: &mut World) {
    issue(j, w, Tool::Rain);
    for _ in 0..35 {
        j.advance(w).unwrap();
    }
    issue(j, w, Tool::Lower);
    issue(j, w, Tool::Raise);
    w.take_sound_events();
}

fn same(a: &World, b: &World) {
    assert_eq!(a.tick(), b.tick());
    assert_eq!(a.families(), b.families());
    assert_eq!(
        a.civilizations().state_hash(),
        b.civilizations().state_hash()
    );
    assert!(a.canonical_bytes().unwrap() == b.canonical_bytes().unwrap());
}

fn resume(data: &[u8]) -> (Journal, World) {
    Journal::reopen_rolling(data, |got| got == data).unwrap()
}

#[test]
fn all_frontier_sizes_use_matching_bound_identity() {
    for side in [64, 96, 128, 256] {
        let w = World::new_frontier(9181, Preset::Watershed, side).unwrap();
        let j = Journal::new_frontier(9181, Preset::Watershed, side).unwrap();
        let candidate = j.new_rolling_copy(&w).unwrap();
        let (_, restored) = resume(&candidate.encode_rolling().unwrap());
        same(&w, &restored);
        assert_eq!(side, restored.side());
        assert!(!j.is_rolling());
    }
}

#[test]
#[ignore = "set AETHERBOX_DEVELOPED_ABJF to the Android 9181 tick-1280 capture"]
fn developed_world_rolls_with_all_residents_and_next_ticks() {
    let path = std::env::var_os("AETHERBOX_DEVELOPED_ABJF").unwrap();
    let data = std::fs::read(path).unwrap();
    let (mut source, mut live) = Journal::reopen(&data).unwrap();
    assert_eq!(live.tick(), 1280);
    assert_eq!(live.civilizations().workers().len(), 4119);
    let mut latest = source
        .new_rolling_copy(&live)
        .unwrap()
        .encode_rolling()
        .unwrap();
    for cycle in 1..=3 {
        let now = Instant::now();
        let (mut staged, mut restored) = resume(&latest);
        let elapsed = now.elapsed();
        same(&live, &restored);
        let (anchor, tail) = staged.rolling_parts().unwrap();
        println!(
            "developed cycle={cycle} tick={} residents={} base={} tail={} restore_us={}",
            live.tick(),
            live.civilizations().workers().len(),
            anchor.len(),
            tail.len(),
            elapsed.as_micros()
        );
        for _ in 0..3 {
            staged.advance(&mut restored).unwrap();
            source.advance(&mut live).unwrap();
            same(&live, &restored);
        }
        staged.roll_frontier(&restored).unwrap();
        latest = staged.encode_rolling().unwrap();
    }
    same(&live, &resume(&latest).1);
}

#[test]
fn opt_in_never_replaces_the_portable_slot_or_exposes_a_fragment() {
    let (j, w) = founding();
    let portable = j.encode();
    let enrolled = j.new_rolling_copy(&w).unwrap();
    assert!(enrolled.is_rolling() && !j.is_rolling());
    assert!(enrolled.encode().is_empty());
    assert!(capture_local_payload(&w, &enrolled).is_err());
    assert_eq!(j.encode(), portable);
    let (base, tail) = enrolled.rolling_parts().unwrap();
    let flat = enrolled.encode_rolling().unwrap();
    assert_eq!(flat.len(), base.len() + tail.len() + 8);
    assert_eq!(tail.len(), 52);
    for bytes in [&flat[..], &base, &tail] {
        assert!(Journal::reopen(bytes).is_err());
    }
    assert!(reopen_local_payload(&portable, &base, |_, _| true).is_err());
    assert!(Journal::reopen_rolling(&portable, |_| true).is_err());
    assert!(Journal::reopen_rolling(&flat, |_| false).is_err());
    assert!(Journal::reopen_rolling_parts(&base, &tail, |_, _| false).is_err());
    let (_, cold) =
        Journal::reopen_rolling_parts(&base, &tail, |a, b| a == &base[..] && b == tail).unwrap();
    same(&w, &cold);
    same(&w, &Journal::reopen(&portable).unwrap().1);
    let mut old = Journal::new(30, Preset::BoxWorld, 32).unwrap();
    let world = World::new(30, Preset::BoxWorld, 32).unwrap();
    let saved = old.encode();
    assert!(old.roll_frontier(&world).is_err());
    assert_eq!(old.encode(), saved);
    assert!(Journal::reopen(&saved).is_ok());
}

#[test]
fn stale_or_corrupt_pair_is_not_an_owner() {
    let (mut j, mut w) = founding();
    j.roll_frontier(&w).unwrap();
    let original = j.encode_rolling().unwrap();
    let (old_base, old_tail) = j.rolling_parts().unwrap();
    continue_play(&mut j, &mut w);
    let (base, tail) = j.rolling_parts().unwrap();
    assert!(Journal::reopen_rolling_parts(&old_base, &tail, |_, _| true).is_err());
    assert!(Journal::reopen_rolling_parts(&base, &old_tail, |_, _| true).is_err());
    for offset in [
        0,
        4,
        8,
        20,
        48,
        original.len() / 2,
        original.len() - 20,
        original.len() - 1,
    ] {
        let mut bad = original.clone();
        bad[offset] ^= 1;
        assert!(Journal::reopen_rolling(&bad, |got| got == original).is_err());
        assert!(Journal::reopen_rolling(&bad, |_| true).is_err());
        assert!(Journal::reopen_rolling(&bad[..offset], |_| true).is_err());
    }
    let (restored, cold) = resume(&original);
    assert_eq!(restored.tick(), 80);
    assert_eq!(cold.tick(), 80);
    assert_eq!(w.tick(), 115);
}

#[test]
fn repeated_rollover_in_memory_retains_one_anchor_and_exact_continuation() {
    let (mut control, mut straight) = founding();
    let (mut rolling, mut w) = Journal::reopen(&control.encode()).unwrap();
    rolling.roll_frontier(&w).unwrap();
    for cycle in 1..=4 {
        let (first, _) = rolling.rolling_parts().unwrap();
        let weak = Arc::downgrade(&first);
        drop(first);
        continue_play(&mut rolling, &mut w);
        assert!(weak.upgrade().is_none());
        continue_play(&mut control, &mut straight);
        let frame = rolling.encode_rolling().unwrap();
        let before = Instant::now();
        (rolling, w) = resume(&frame);
        let elapsed = before.elapsed();
        same(&straight, &w);
        assert!(rolling.encode_rolling().unwrap() == frame);
        let (base, tail) = rolling.rolling_parts().unwrap();
        println!(
            "cycle={cycle} tick={} residents={} base={} tail={} restore_us={}",
            w.tick(),
            w.civilizations().workers().len(),
            base.len(),
            tail.len(),
            elapsed.as_micros()
        );
        assert!(Arc::ptr_eq(&base, &rolling.rolling_parts().unwrap().0));
        assert!(base.len() <= rollover::MAX_BASE_BYTES && tail.len() <= rollover::MAX_TAIL_BYTES);
    }
}

#[test]
fn one_tick_can_cross_the_historical_command_budget_without_dropping_accepted_input() {
    let mut w = World::new_peaceful_frontier(17, Preset::BoxWorld, 64).unwrap();
    let mut j = Journal::new_peaceful_frontier(17, Preset::BoxWorld, 64).unwrap();
    j.roll_frontier(&w).unwrap();
    for i in 0..MAX_COMMANDS + 3 {
        if i == rollover::MAX_TAIL_COMMANDS {
            let before = j.encode_rolling().unwrap();
            assert!(j
                .commit(
                    &mut w,
                    Command::Terrain {
                        x: 64,
                        y: 1,
                        tool: Tool::Raise
                    }
                )
                .is_err());
            assert_eq!(j.encode_rolling().unwrap(), before);
        }
        issue(
            &mut j,
            &mut w,
            if i % 2 == 0 { Tool::Raise } else { Tool::Lower },
        );
    }
    assert_eq!(j.tick(), 0);
    assert_eq!(j.rolling_parts().unwrap().1.len(), 52 + 3 * 32);
    let (mut copy, mut restored) = resume(&j.encode_rolling().unwrap());
    assert!(restored.civilizations().peaceful());
    same(&restored, &w);
    copy.advance(&mut restored).unwrap();
    j.advance(&mut w).unwrap();
    same(&restored, &w);
}

#[test]
#[ignore = "starts a new copy of the same test executable for each authenticated restart"]
fn process_restarts_match_uninterrupted_play() {
    let (mut control, mut uninterrupted) = founding();
    let mut bytes = control
        .new_rolling_copy(&uninterrupted)
        .unwrap()
        .encode_rolling()
        .unwrap();
    for i in 1..=4 {
        let mut child = Process::new(std::env::current_exe().unwrap())
            .args([
                "--ignored",
                "--exact",
                "restart_worker",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("AETHERBOX_ROLLOVER_WORKER", "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let pid = child.id();
        let mut pipe = child.stdin.take().unwrap();
        // Trusted reference and candidate are supplied independently; the
        // child only admits exact equality, like the in-memory test provider.
        pipe.write_all(&bytes).unwrap();
        pipe.write_all(&bytes).unwrap();
        drop(pipe);
        let result = child.wait_with_output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        bytes = result.stderr;
        let (j, resumed) = resume(&bytes);
        continue_play(&mut control, &mut uninterrupted);
        same(&uninterrupted, &resumed);
        let (anchor, tail) = j.rolling_parts().unwrap();
        println!(
            "generation={i} child={pid} exited=true tick={} people={} base={} tail={}",
            resumed.tick(),
            resumed.civilizations().workers().len(),
            anchor.len(),
            tail.len()
        );
    }
}

#[test]
#[ignore = "pipe worker for process_restarts_match_uninterrupted_play"]
fn restart_worker() {
    if std::env::var("AETHERBOX_ROLLOVER_WORKER").as_deref() != Ok("1") {
        return;
    }
    let mut b = Vec::new();
    std::io::stdin()
        .take((2 * rollover::MAX_BYTES + 1) as u64)
        .read_to_end(&mut b)
        .unwrap();
    let (reference, candidate) = b.split_at(b.len() / 2);
    let (mut j, mut w) = Journal::reopen_rolling(candidate, |bytes| bytes == reference).unwrap();
    continue_play(&mut j, &mut w);
    std::io::stderr()
        .write_all(&j.encode_rolling().unwrap())
        .unwrap();
}

#[test]
#[ignore = "optimized endurance run through the old 65,536-tick ceiling"]
fn actual_frontier_clock_outlives_portable_replay_budget() {
    let mut w = World::new_frontier(33, Preset::Wasteland, 64).unwrap();
    let mut j = Journal::new_frontier(33, Preset::Wasteland, 64).unwrap();
    assert_eq!(j.replay_ticks_remaining(), MAX_TICK);
    j.roll_frontier(&w).unwrap();
    let started = Instant::now();
    for t in 1..=MAX_TICK + 4 {
        j.advance(&mut w).unwrap();
        if t % 8192 == 0 || t > MAX_TICK {
            let bytes = j.encode_rolling().unwrap();
            let (cold, restored) = resume(&bytes);
            same(&w, &restored);
            println!(
                "tick={} elapsed_s={} base_bytes={} tail_bytes={}",
                t,
                started.elapsed().as_secs(),
                cold.rolling_parts().unwrap().0.len(),
                cold.rolling_parts().unwrap().1.len()
            );
            (j, w) = (cold, restored);
        }
    }
    issue(&mut j, &mut w, Tool::Rain);
    j.roll_frontier(&w).unwrap();
    let (mut c, mut after) = resume(&j.encode_rolling().unwrap());
    c.advance(&mut after).unwrap();
    j.advance(&mut w).unwrap();
    same(&after, &w);
    assert_eq!(after.tick(), MAX_TICK + 5);
}
