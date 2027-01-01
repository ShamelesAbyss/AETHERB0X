use aetherbox::{
    calamities::CalamityKind,
    checkpoint_sections::Binding,
    civilizations::{Culture, Decree, MaritimeKind, VoyagePurpose, FORT_MAX_HP},
    durable_world,
    journal::{Command, Journal, JournalError, Receipt},
    powers::{Age, Direction},
    skyfronts::{FrontKind, FrontSpec},
    staged_world_checkpoint::capture_staged_world,
    staged_world_install::reopen_world,
    Preset, Ruleset, Tool, World,
};
use eidolith::{entropy::EntropyMaterial, nexus::crc32_ieee};
use std::time::Instant;

fn fix_crc(bytes: &mut [u8]) {
    let end = bytes.len() - 4;
    let crc = crc32_ieee(&bytes[..end]);
    bytes[end..].copy_from_slice(&crc.to_le_bytes());
}

fn commit_both(
    j: &mut Journal,
    durable: &mut World,
    oracle: &mut World,
    cmd: Command,
) -> Receipt {
    let r = j
        .commit(durable, cmd)
        .unwrap_or_else(|e| panic!("commit failed for {cmd:?} at tick {}: {e:?}", durable.tick()));
    match cmd {
        Command::Terrain { x, y, tool } => {
            oracle
                .apply(aetherbox::Input {
                    tick: oracle.tick(),
                    x,
                    y,
                    tool,
                })
                .unwrap();
        }
        Command::Found { x, y, culture } => {
            oracle.found(culture, x, y).unwrap();
        }
        Command::Decree { a, b, kind } => {
            oracle.decree(a, b, kind).unwrap();
        }
        Command::Age(age) => {
            oracle.set_age(oracle.tick(), age).unwrap();
        }
        Command::AgeCycle(on) => {
            oracle.set_age_cycle(on).unwrap();
        }
        Command::Skyfront(spec) => {
            oracle.cast_skyfront(spec).unwrap();
        }
        Command::Supply { origin, destination } => {
            oracle.launch_supply(origin, destination).unwrap();
        }
        other => panic!("unexpected helper command: {other:?}"),
    }
    r
}

fn step_both(j: &mut Journal, durable: &mut World, oracle: &mut World) {
    j.advance(durable).unwrap();
    oracle.advance().unwrap();
}

#[test]
fn wide_v020_crosses_tick_4096_with_live_paid_voyage_and_changing_condition() {
    const SIDE: u16 = 128;
    const SEED: u64 = 4507;
    const PRESET: Preset = Preset::BoxWorld;
    let started = Instant::now();

    let mut j = Journal::new_with_ruleset(SEED, PRESET, SIDE, Ruleset::V020).unwrap();
    j.enable_durable_rollover();
    let mut w = World::new_with_ruleset(SEED, PRESET, SIDE, Ruleset::V020).unwrap();
    let mut oracle = World::new_with_ruleset(SEED, PRESET, SIDE, Ruleset::V020).unwrap();

    // Build two fertile coastal shores separated by a clean 5-tile open-water channel
    // directly touching both town centers (mirrors harbor_pact.rs geometry),
    // entirely via ordinary journal commands (no hidden stock or debug edits).
    for tile in [(60, 64), (66, 64)] {
        for _ in 0..3 {
            commit_both(
                &mut j,
                &mut w,
                &mut oracle,
                Command::Terrain {
                    x: tile.0,
                    y: tile.1,
                    tool: Tool::Raise,
                },
            );
        }
    }
    for y in 61..=67 {
        for x in 57..=60 {
            commit_both(
                &mut j,
                &mut w,
                &mut oracle,
                Command::Terrain {
                    x,
                    y,
                    tool: Tool::Paint(EntropyMaterial::Soil),
                },
            );
            if x <= 58 {
                commit_both(
                    &mut j,
                    &mut w,
                    &mut oracle,
                    Command::Terrain {
                        x,
                        y,
                        tool: Tool::Paint(EntropyMaterial::Timber),
                    },
                );
            }
        }
        for x in 66..=69 {
            commit_both(
                &mut j,
                &mut w,
                &mut oracle,
                Command::Terrain {
                    x,
                    y,
                    tool: Tool::Paint(EntropyMaterial::Soil),
                },
            );
        }
    }
    let Receipt::Found(t1) = commit_both(
        &mut j,
        &mut w,
        &mut oracle,
        Command::Found {
            x: 60,
            y: 64,
            culture: Culture::Verdant,
        },
    ) else {
        panic!("expected town 1");
    };
    let Receipt::Found(t2) = commit_both(
        &mut j,
        &mut w,
        &mut oracle,
        Command::Found {
            x: 66,
            y: 64,
            culture: Culture::Emberborn,
        },
    ) else {
        panic!("expected town 2");
    };
    // Build the coastal water channel AFTER founding both towns so town centers stay dry
    // while open water directly touches (60, 64) and (66, 64).
    for y in 63..=65 {
        for x in 61..=65 {
            for _ in 0..4 {
                commit_both(&mut j, &mut w, &mut oracle, Command::Terrain { x, y, tool: Tool::Lower });
            }
            for _ in 0..8 {
                if w.cell(x, y).unwrap().water_mu >= 320 {
                    break;
                }
                commit_both(&mut j, &mut w, &mut oracle, Command::Terrain { x, y, tool: Tool::Rain });
            }
        }
    }
    commit_both(
        &mut j,
        &mut w,
        &mut oracle,
        Command::Decree {
            a: t1,
            b: t2,
            kind: Decree::Alliance,
        },
    );
    commit_both(&mut j, &mut w, &mut oracle, Command::AgeCycle(true));
    assert_eq!(w.canonical_bytes().unwrap(), oracle.canonical_bytes().unwrap());

    // Advance across the old 4,096 replay ceiling on 128x128!
    for t in 0..4100 {
        // Replant the timber grove near tick 4020 so Verdant has real felled wood
        // alongside its foraged food for the paid post-4096 Supply voyage (mirrors harbor_pact.rs).
        if t == 4020 || t == 4050 || t == 4080 {
            for y in 62..=66 {
                for x in 57..=58 {
                    commit_both(
                        &mut j,
                        &mut w,
                        &mut oracle,
                        Command::Terrain {
                            x,
                            y,
                            tool: Tool::Paint(EntropyMaterial::Timber),
                        },
                    );
                }
            }
        }
        step_both(&mut j, &mut w, &mut oracle);
    }
    assert_eq!(w.tick(), 4100);
    assert!(j.is_anchored());
    assert!(j.anchor_tick() >= 2048);
    assert_eq!(w.canonical_bytes().unwrap(), oracle.canonical_bytes().unwrap());

    // Verify we crossed the old boundary with real changing conditions (Age cycle + Skyfront)
    // and launch a real paid Supply voyage strictly AFTER tick 4,096.
    commit_both(&mut j, &mut w, &mut oracle, Command::Age(Age::Frostveil));
    commit_both(
        &mut j,
        &mut w,
        &mut oracle,
        Command::Skyfront(FrontSpec {
            x: 58,
            y: 62,
            direction: Direction::East,
            kind: FrontKind::Rain,
            half_width: 1,
            steps: aetherbox::skyfronts::MAX_STEPS,
        }),
    );

    // Ensure Verdant has real gathered food/wood if needed; if residents haven't hit 100 food,
    // wait a short bounded window for genuine foraging before launching Supply.
    let mut launched = false;
    for _ in 0..80 {
        if j.commit(
            &mut w,
            Command::Supply {
                origin: t1,
                destination: t2,
            },
        )
        .is_ok()
        {
            oracle.launch_supply(t1, t2).unwrap();
            launched = true;
            break;
        }
        step_both(&mut j, &mut w, &mut oracle);
    }
    assert!(
        launched,
        "Verdant should lawfully launch a paid Supply voyage after tick 4096 (town={:?}, preview={:?})",
        w.civilizations().towns()[0],
        w.voyage_preview(t1, t2, VoyagePurpose::Supply)
    );

    // Advance 2 ticks so the paid Supply voyage is actively IN TRANSIT over water.
    step_both(&mut j, &mut w, &mut oracle);
    step_both(&mut j, &mut w, &mut oracle);
    assert_eq!(w.civilizations().voyages().len(), 1);
    let active_voyage = w.civilizations().voyages()[0].clone();
    assert_eq!(active_voyage.purpose, VoyagePurpose::Supply);
    let save_tick = w.tick();
    assert!(save_tick > 4096);

    let save_started = Instant::now();
    let saved = j.encode();
    let save_elapsed = save_started.elapsed();
    assert_eq!(&saved[..4], b"ABD1");
    assert!(saved.len() <= durable_world::MAX_BYTES);

    if let Some(path) = std::env::var_os("AETHERBOX_M6_FIXTURE_PATH") {
        std::fs::write(path, &saved).unwrap();
    }

    let reopen_started = Instant::now();
    let (mut cold_j, mut cold_w) = Journal::reopen(&saved).unwrap();
    let reopen_elapsed = reopen_started.elapsed();
    eprintln!(
        "M6 128x128 tick={save_tick} anchor={} abd1_bytes={} save={save_elapsed:?} cold_reopen={reopen_elapsed:?} total_so_far={:?}",
        j.anchor_tick(),
        saved.len(),
        started.elapsed()
    );

    assert_eq!(cold_w.ruleset(), Ruleset::V020);
    assert_eq!(cold_w.tick(), save_tick);
    assert_eq!(cold_w.age(), oracle.age());
    assert_eq!(cold_w.age_cycle(), oracle.age_cycle());
    assert_eq!(cold_w.skyfronts().unwrap().encode(), oracle.skyfronts().unwrap().encode());
    assert_eq!(cold_w.civilizations().voyages(), oracle.civilizations().voyages());
    assert_eq!(cold_w.canonical_bytes().unwrap(), oracle.canonical_bytes().unwrap());
    assert_eq!(cold_j.encode(), saved);

    // Continue both reopened world and uninterrupted oracle for +64 more ticks
    // through voyage delivery, crew return, and weather progression.
    for step in 0..64 {
        cold_j.advance(&mut cold_w).unwrap();
        j.advance(&mut w).unwrap();
        oracle.advance().unwrap();
        if step == 20 {
            cold_j
                .commit(&mut cold_w, Command::Terrain { x: 100, y: 100, tool: Tool::Raise })
                .unwrap();
            commit_both(
                &mut j,
                &mut w,
                &mut oracle,
                Command::Terrain { x: 100, y: 100, tool: Tool::Raise },
            );
        }
        assert_eq!(
            cold_w.canonical_bytes().unwrap(),
            oracle.canonical_bytes().unwrap(),
            "diverged at tick {}",
            cold_w.tick()
        );
    }
    assert_eq!(cold_j.encode(), j.encode());
    assert!(cold_w
        .civilizations()
        .maritime_events()
        .any(|e| e.kind == MaritimeKind::Delivered && e.passenger == active_voyage.passenger));
    assert!(cold_w
        .civilizations()
        .maritime_events()
        .any(|e| e.kind == MaritimeKind::Returned && e.passenger == active_voyage.passenger));
}

#[test]
fn v020_civ3_and_cal2_round_trip_construction_fort_damage_and_burst_cooldown() {
    let mut j = Journal::new_with_ruleset(77, Preset::BoxWorld, 48, Ruleset::V020).unwrap();
    j.enable_durable_rollover();
    let mut w = World::new_with_ruleset(77, Preset::BoxWorld, 48, Ruleset::V020).unwrap();
    for y in 18..=30 {
        for x in 18..=30 {
            j.commit(
                &mut w,
                Command::Terrain {
                    x,
                    y,
                    tool: Tool::Paint(EntropyMaterial::Soil),
                },
            )
            .unwrap();
        }
    }
    let Receipt::Found(t1) = j
        .commit(
            &mut w,
            Command::Found {
                x: 24,
                y: 24,
                culture: Culture::Dawnfolk,
            },
        )
        .unwrap()
    else {
        panic!("expected town");
    };
    let Receipt::Summoned(boss) = j
        .commit(
            &mut w,
            Command::Summon {
                kind: CalamityKind::Cindercoil,
                x: 26,
                y: 24,
            },
        )
        .unwrap()
    else {
        panic!("expected boss");
    };
    j.commit(&mut w, Command::DriveCalamity { id: boss, dx: 1, dy: 0 })
        .unwrap();
    j.commit(&mut w, Command::CalamityBurst { id: boss, dx: 1, dy: 0 })
        .unwrap();
    // Immediate repeat burst is rejected by cooldown.
    assert!(j
        .commit(&mut w, Command::CalamityBurst { id: boss, dx: 1, dy: 0 })
        .is_err());

    // Advance so construction/gathering and burst projectiles advance.
    for _ in 0..3 {
        j.advance(&mut w).unwrap();
    }
    assert!(w.calamities().encounters()[0].last_burst().is_some());
    assert!(w.civilizations().fort_hp(t1) <= FORT_MAX_HP);

    let staged = capture_staged_world(&w).unwrap();
    let binding = Binding {
        seed: 77,
        side: 48,
        tick: w.tick(),
    };
    let cold_staged = reopen_world(&staged, binding, Preset::BoxWorld, None).unwrap();
    assert_eq!(cold_staged.ruleset(), Ruleset::V020);
    assert_eq!(cold_staged.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
    assert_eq!(
        cold_staged.calamities().encounters()[0].last_burst(),
        w.calamities().encounters()[0].last_burst()
    );

    j.rollover_checkpoint(&w).unwrap();
    let abw = j.encode();
    assert_eq!(&abw[..4], b"ABD1");
    let (mut cold_j, mut cold_w) = Journal::reopen(&abw).unwrap();
    assert_eq!(cold_w.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
    // Burst cooldown MUST survive cold reopen!
    assert!(cold_j
        .commit(&mut cold_w, Command::CalamityBurst { id: boss, dx: 1, dy: 0 })
        .is_err());
    for _ in 0..4 {
        cold_j.advance(&mut cold_w).unwrap();
        j.advance(&mut w).unwrap();
    }
    // After cooldown expires, burst succeeds identically on both!
    assert_eq!(
        cold_j
            .commit(&mut cold_w, Command::CalamityBurst { id: boss, dx: 1, dy: 0 })
            .unwrap(),
        j.commit(&mut w, Command::CalamityBurst { id: boss, dx: 1, dy: 0 })
            .unwrap()
    );
    assert_eq!(cold_w.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
}

#[test]
fn abw1_negative_matrix_rejects_corrupt_truncated_wrong_world_and_tampered_headers() {
    let mut j = Journal::new_with_ruleset(12, Preset::BoxWorld, 32, Ruleset::V020).unwrap();
    j.enable_durable_rollover();
    let mut w = World::new_with_ruleset(12, Preset::BoxWorld, 32, Ruleset::V020).unwrap();
    j.commit(
        &mut w,
        Command::Terrain {
            x: 8,
            y: 8,
            tool: Tool::Raise,
        },
    )
    .unwrap();
    j.advance(&mut w).unwrap();
    j.rollover_checkpoint(&w).unwrap();
    j.commit(
        &mut w,
        Command::Terrain {
            x: 9,
            y: 9,
            tool: Tool::Raise,
        },
    )
    .unwrap();
    let valid = j.encode();
    assert_eq!(&valid[..4], b"ABD1");
    assert!(Journal::reopen(&valid).is_ok());

    // Truncation matrix.
    for len in [0, 4, 20, 43, 44, valid.len() / 2, valid.len() - 5, valid.len() - 1] {
        assert!(Journal::reopen(&valid[..len]).is_err(), "accepted truncation at {len}");
    }
    // Unsupported future versions.
    for tag in [b"ABD2", b"ABD9", b"ABJ9"] {
        let mut bad = valid.clone();
        bad[..4].copy_from_slice(tag);
        fix_crc(&mut bad);
        assert!(Journal::reopen(&bad).is_err(), "accepted unsupported {tag:?}");
    }
    // Corrupt CRC and payload bytes.
    let mut bad_crc = valid.clone();
    *bad_crc.last_mut().unwrap() ^= 1;
    assert!(matches!(Journal::reopen(&bad_crc), Err(JournalError::Checksum)));
    let mut bad_body = valid.clone();
    bad_body[50] ^= 0x55;
    fix_crc(&mut bad_body);
    assert!(Journal::reopen(&bad_body).is_err());

    // Wrong world metadata (seed, side, preset, ruleset, side=256, flags!=0, anchor>terminal, huge suffix).
    let mut bad_seed = valid.clone();
    bad_seed[4] ^= 1;
    fix_crc(&mut bad_seed);
    assert!(Journal::reopen(&bad_seed).is_err());

    let mut bad_side = valid.clone();
    bad_side[12..14].copy_from_slice(&64u16.to_le_bytes());
    fix_crc(&mut bad_side);
    assert!(Journal::reopen(&bad_side).is_err());

    let mut side_256 = valid.clone();
    side_256[12..14].copy_from_slice(&256u16.to_le_bytes());
    fix_crc(&mut side_256);
    assert!(Journal::reopen(&side_256).is_err());

    let mut bad_preset = valid.clone();
    bad_preset[14] = 1;
    fix_crc(&mut bad_preset);
    assert!(Journal::reopen(&bad_preset).is_err());

    let mut bad_rule = valid.clone();
    bad_rule[15] = 0;
    fix_crc(&mut bad_rule);
    assert!(Journal::reopen(&bad_rule).is_err());

    let mut bad_flags = valid.clone();
    bad_flags[42] = 1;
    fix_crc(&mut bad_flags);
    assert!(Journal::reopen(&bad_flags).is_err());

    let mut bad_ticks = valid.clone();
    bad_ticks[16..24].copy_from_slice(&9u64.to_le_bytes());
    fix_crc(&mut bad_ticks);
    assert!(Journal::reopen(&bad_ticks).is_err());

    let mut huge_suffix = valid.clone();
    huge_suffix[24..32].copy_from_slice(&(1 + durable_world::MAX_SUFFIX_TICKS + 1).to_le_bytes());
    fix_crc(&mut huge_suffix);
    assert!(Journal::reopen(&huge_suffix).is_err());

    // Forged unconsumed paid CraftReceipt.
    let mut forged_paid = valid.clone();
    forged_paid[40..42].copy_from_slice(&1u16.to_le_bytes());
    let fake_receipt = [0u8; aetherbox::industry::RECEIPT_BYTES];
    forged_paid.splice(44..44, fake_receipt);
    fix_crc(&mut forged_paid);
    assert!(Journal::reopen(&forged_paid).is_err());
}

#[test]
fn unsupported_histories_fail_closed_without_mutating_world_or_journal() {
    let mut j = Journal::new_with_ruleset(19, Preset::BoxWorld, 32, Ruleset::V020).unwrap();
    j.enable_durable_rollover();
    let mut w = World::new_with_ruleset(19, Preset::BoxWorld, 32, Ruleset::V020).unwrap();
    j.commit(&mut w, Command::SetCivicExpansion(true)).unwrap();
    let before_w = w.canonical_bytes().unwrap();
    let before_j = j.encode();
    assert!(matches!(j.rollover_checkpoint(&w), Err(JournalError::Limit)));
    assert!(!j.is_anchored());
    assert_eq!(w.canonical_bytes().unwrap(), before_w);
    assert_eq!(j.encode(), before_j);
}
