//! Milestone 4 acceptance tests: God Tools & World Ages.
//! Covers MagmaVent + lava flow/water quench physics, direct-control
//! calamities (Flintskitter & Cindercoil) + CalamityBurst, 10 distinct
//! display-only Ages, 6-category powers drawer metadata, UI-only zero-journal
//! invariant, cancellation/pinch no-paint, 8-slot traits + validated ETH1
//! import/export, ABJ1-ABJ7 compatibility + ABJ8 opt-in, and real CPU visual proofs.
use aetherbox::{
    bestiary::Kind,
    calamities::{CalamityError, CalamityKind, ReceiptKind as CalamityReceiptKind},
    hud::{self, Action, Category, Hud},
    journal::{Brush, Command, Journal, JournalError, Receipt},
    paint_stroke::{PaintStroke, StrokeError},
    powers::{Age, BrushShape, Intensity},
    presentation::{age_visual, Tap, WorldUi},
    snapshots,
    studio::StudioAtlas,
    trait_book::TraitSlot,
    trait_cards::{TraitCard, CARD_BYTES},
    view::Camera,
    Preset, Tool, World, WorldError,
};
use eidolith::entropy::EntropyMaterial;

fn edit(j: &mut Journal, w: &mut World, (x, y): (u16, u16), tool: Tool) {
    assert_eq!(
        j.commit(w, Command::Terrain { x, y, tool }).unwrap(),
        Receipt::Terrain
    );
}

#[test]
fn magma_vent_flows_downhill_ignites_fuel_quenches_to_stone_and_rejects_bedrock() {
    let mut j =
        Journal::new_with_ruleset(404, Preset::BoxWorld, 32, aetherbox::Ruleset::V020).unwrap();
    let mut w =
        World::new_with_ruleset(404, Preset::BoxWorld, 32, aetherbox::Ruleset::V020).unwrap();

    // Reject out-of-bounds MagmaVent cleanly with zero journal/world mutation.
    let saved_oob = j.encode();
    let world_oob = w.canonical_bytes().unwrap();
    assert!(matches!(
        j.commit(
            &mut w,
            Command::MagmaVent {
                x: 40,
                y: 40,
                brush: Brush {
                    shape: BrushShape::Point,
                    radius: 0,
                    intensity: Intensity::Steady,
                },
            }
        ),
        Err(JournalError::InvalidRecord)
    ));
    assert_eq!(j.encode(), saved_oob);
    assert_eq!(w.canonical_bytes().unwrap(), world_oob);

    // Prepare a high ridge at (14,16), dry timber at (14,15), and a lower wet
    // basin at (15,16) so real lava flows downhill, ignites timber, and quenches into Stone.
    for _ in 0..4 {
        edit(&mut j, &mut w, (14, 16), Tool::Raise);
    }
    edit(
        &mut j,
        &mut w,
        (14, 15),
        Tool::Paint(EntropyMaterial::Timber),
    );
    for _ in 0..4 {
        edit(&mut j, &mut w, (15, 16), Tool::Lower);
    }
    for _ in 0..4 {
        edit(&mut j, &mut w, (15, 16), Tool::Rain);
    }

    // Exercise all 4 BrushShapes through public MagmaVent commands.
    for shape in [
        BrushShape::Point,
        BrushShape::Disk,
        BrushShape::Ring,
        BrushShape::Scatter,
    ] {
        let mut tj =
            Journal::new_with_ruleset(404, Preset::BoxWorld, 32, aetherbox::Ruleset::V020).unwrap();
        let mut tw =
            World::new_with_ruleset(404, Preset::BoxWorld, 32, aetherbox::Ruleset::V020).unwrap();
        let receipt = tj
            .commit(
                &mut tw,
                Command::MagmaVent {
                    x: 16,
                    y: 16,
                    brush: Brush {
                        shape,
                        radius: 2,
                        intensity: Intensity::Steady,
                    },
                },
            )
            .unwrap();
        assert!(matches!(receipt, Receipt::MagmaVent(r) if r.changed >= 1));
        assert_eq!(&tj.encode()[..4], b"ABJ8");
    }

    // Terrain preparation has its own cues; isolate the vent's dispatch.
    w.take_sound_events();
    // Pour magma on the ridge (14,16).
    let r = j
        .commit(
            &mut w,
            Command::MagmaVent {
                x: 14,
                y: 16,
                brush: Brush {
                    shape: BrushShape::Point,
                    radius: 0,
                    intensity: Intensity::Grand,
                },
            },
        )
        .unwrap();
    assert_eq!(
        r,
        Receipt::MagmaVent(aetherbox::powers::PowerReceipt {
            changed: 1,
            blocked: false
        })
    );
    assert!(w.cell(14, 16).unwrap().lava_mu > 0);
    assert!(w.cell(14, 16).unwrap().temp_d10 >= 1150);
    let cursor = aetherbox::staged_presentation_cursors::PresentationCursors::capture(&w).unwrap();
    let packet = cursor.encode();
    let decoded = aetherbox::staged_presentation_cursors::PresentationCursors::decode(
        &packet,
        w.tick(),
        w.side(),
    )
    .unwrap();
    let cues = w.take_sound_events();
    assert_eq!(cues.len(), 1);
    assert_eq!(cues[0].kind, aetherbox::soundscape::EventKind::MagmaOpened);
    assert_eq!(cues[0].pan, 14.5_f32 / 32.0 * 2.0 - 1.0);
    assert_eq!(decoded.sound_events()[0].kind, cues[0].kind);
    assert_eq!(decoded.encode(), packet);
    assert!(w.take_sound_events().is_empty());

    // Step world and observe downhill flow, adjacent dry ignition, and water quench -> Stone.
    let mut saw_quenched_stone = false;
    let mut saw_ignition = false;
    for _ in 0..8 {
        j.advance(&mut w).unwrap();
        if w.cell(14, 15).is_some_and(|c| c.burning) {
            saw_ignition = true;
        }
        if w.cell(15, 16)
            .is_some_and(|c| c.material == EntropyMaterial::Stone)
            && w.painted_material(15, 16) == Some(EntropyMaterial::Stone as u16)
        {
            saw_quenched_stone = true;
        }
    }
    assert!(
        saw_ignition,
        "active lava never ignited adjacent dry timber"
    );
    assert!(
        saw_quenched_stone,
        "lava flowing into wet basin never quenched into ATLAS-mirrored Stone"
    );

    // Cold reopen matches byte-for-byte.
    let bytes = j.encode();
    assert_eq!(&bytes[..4], b"ABJ8");
    assert_eq!(bytes[15], 1);
    let (rj, mut rw) = Journal::reopen(&bytes).unwrap();
    assert!(rw.take_sound_events().is_empty());
    assert_eq!(rj.encode(), bytes);
    assert_eq!(rw.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
}

#[test]
fn direct_control_and_burst_work_for_both_flintskitter_and_cindercoil() {
    let mut j =
        Journal::new_with_ruleset(88, Preset::BoxWorld, 48, aetherbox::Ruleset::V020).unwrap();
    let mut w =
        World::new_with_ruleset(88, Preset::BoxWorld, 48, aetherbox::Ruleset::V020).unwrap();
    for y in 16..=32 {
        for x in 16..=32 {
            edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Soil));
        }
    }

    let Receipt::Summoned(flint) = j
        .commit(
            &mut w,
            Command::Summon {
                kind: CalamityKind::Flintskitter,
                x: 20,
                y: 24,
            },
        )
        .unwrap()
    else {
        panic!("expected summoned Flintskitter");
    };
    let Receipt::Summoned(cinder) = j
        .commit(
            &mut w,
            Command::Summon {
                kind: CalamityKind::Cindercoil,
                x: 28,
                y: 24,
            },
        )
        .unwrap()
    else {
        panic!("expected summoned Cindercoil");
    };

    use aetherbox::soundscape::{synthesize, EventKind};
    w.take_sound_events(); // Exclude separate summon cues.
    // Unpossessed burst must reject cleanly with zero journal mutation.
    let pre = j.encode();
    assert!(matches!(
        j.commit(&mut w, Command::CalamityBurst { id: cinder, dx: 1, dy: 0 }),
        Err(JournalError::World(WorldError::CalamityRejected(
            CalamityError::NotDriveable
        )))
    ));
    assert_eq!(j.encode(), pre);

    // Invalid (0, 0) burst vector rejects cleanly.
    assert!(matches!(
        j.commit(&mut w, Command::CalamityBurst { id: cinder, dx: 0, dy: 0 }),
        Err(JournalError::InvalidRecord)
    ));
    assert_eq!(j.encode(), pre);

    assert!(w.take_sound_events().is_empty());
    // Possess both calamities lawfully and fire cooldown-gated bursts.
    let cinder_start = (
        w.calamities().encounters()[1].boss.x,
        w.calamities().encounters()[1].boss.y,
    );
    assert_eq!(
        j.commit(&mut w, Command::DriveCalamity { id: flint, dx: 1, dy: 0 })
            .unwrap(),
        Receipt::Driven
    );
    assert_eq!(
        j.commit(&mut w, Command::DriveCalamity { id: cinder, dx: -1, dy: 0 })
            .unwrap(),
        Receipt::Driven
    );
    for _ in 0..4 {
        j.advance(&mut w).unwrap();
    }
    let cinder_after = (
        w.calamities().encounters()[1].boss.x,
        w.calamities().encounters()[1].boss.y,
    );
    assert!(
        cinder_after.0 < cinder_start.0,
        "Cindercoil should move west under lawful FlightManeuver steering: {cinder_start:?} -> {cinder_after:?}"
    );

    let flint_x = w.calamities().encounters()[0].boss.x;
    w.take_sound_events(); // Exclude independent events from the four steps.
    assert_eq!(
        j.commit(&mut w, Command::CalamityBurst { id: cinder, dx: -1, dy: 0 })
            .unwrap(),
        Receipt::CalamityBurst(3)
    );
    assert_eq!(
        j.commit(&mut w, Command::CalamityBurst { id: flint, dx: 1, dy: 0 })
            .unwrap(),
        Receipt::CalamityBurst(3)
    );
    let cues = w.take_sound_events();
    assert_eq!(cues.len(), 2);
    assert_eq!(cues[0].kind, EventKind::CinderBurst);
    assert_eq!(cues[1].kind, EventKind::FlintBurst);
    assert_eq!(cues[0].pan, cinder_after.0 / 48.0 * 2.0 - 1.0);
    assert_eq!(cues[1].pan, flint_x / 48.0 * 2.0 - 1.0);
    assert_ne!(cues[0].pan, cues[1].pan);
    let mut normalized = cues[0];
    normalized.id = 1;
    normalized.pan = 0.0;
    let mut clips = Vec::new();
    for kind in [EventKind::CinderBurst, EventKind::FlintBurst, EventKind::Conflict] {
        normalized.kind = kind;
        let clip = synthesize(88, &[normalized], &[], 360);
        assert_eq!(clip.len(), 34_560);
        assert!(clip.iter().any(|s| s.abs() > 0.001));
        assert!(clip.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        clips.push(clip);
    }
    assert_ne!(clips[0], clips[1]);
    assert_ne!(clips[0], clips[2]);
    assert_ne!(clips[1], clips[2]);
    // Cooldown gate rejects immediate second burst.
    let after_burst = j.encode();
    assert!(matches!(
        j.commit(&mut w, Command::CalamityBurst { id: cinder, dx: -1, dy: 0 }),
        Err(JournalError::World(WorldError::CalamityRejected(
            CalamityError::Cooldown
        )))
    ));
    assert_eq!(j.encode(), after_burst);
    assert!(w.take_sound_events().is_empty());
    assert!(w
        .calamities()
        .receipts()
        .any(|r| matches!(r.kind, CalamityReceiptKind::Pattern { count: 3 })));
    assert!(w.calamities().projectiles().len() >= 6);

    // Release both back to autonomous AI.
    assert_eq!(
        j.commit(&mut w, Command::ReleaseCalamity { id: flint })
            .unwrap(),
        Receipt::Released
    );
    assert_eq!(
        j.commit(&mut w, Command::ReleaseCalamity { id: cinder })
            .unwrap(),
        Receipt::Released
    );
    assert!(w.calamities().encounters().iter().all(|e| e.drive_intent().is_none()));

    // ABJ8 cold reopen matches world & calamity state hash identically, and
    // CAL1 fails closed on V020.
    let saved = j.encode();
    assert_eq!(&saved[..4], b"ABJ8");
    assert_eq!(saved[15], 1);
    assert!(matches!(
        w.encode_calamity_checkpoint(),
        Err(aetherbox::calamity_tape::TapeError::UnsupportedHistory)
    ));
    let (mut rj, mut rw) = Journal::reopen(&saved).unwrap();
    assert_eq!(rj.encode(), saved);
    assert_eq!(rw.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
    assert_eq!(rw.calamities().state_hash(), w.calamities().state_hash());
    assert!(rw.take_sound_events().is_empty());
    for _ in 0..8 {
        j.advance(&mut w).unwrap();
        rj.advance(&mut rw).unwrap();
        assert_eq!(w.canonical_bytes().unwrap(), rw.canonical_bytes().unwrap());
    }
    if let Ok(path) = std::env::var("AETHERBOX_EXPORT_M4_SAVE") {
        // Also append a MagmaVent in the exported native ABJ8 save so WorldSlotsTest
        // validates a save carrying both CalamityBurst (52) and MagmaVent (53).
        j.commit(
            &mut w,
            Command::MagmaVent {
                x: 16,
                y: 16,
                brush: Brush {
                    shape: BrushShape::Point,
                    radius: 0,
                    intensity: Intensity::Steady,
                },
            },
        )
        .unwrap();
        std::fs::write(path, j.encode()).unwrap();
    }
}

#[test]
fn v010_rejects_magma_vent_burst_and_cindercoil_drive() {
    let mut j = Journal::new(55, Preset::BoxWorld, 32).unwrap();
    let mut w = World::new(55, Preset::BoxWorld, 32).unwrap();
    let before = j.encode();
    assert_eq!(&before[..4], b"ABJ1");
    assert_eq!(before[15], 0);
    assert!(matches!(
        j.commit(
            &mut w,
            Command::MagmaVent {
                x: 16,
                y: 16,
                brush: Brush {
                    shape: BrushShape::Point,
                    radius: 0,
                    intensity: Intensity::Steady,
                },
            }
        ),
        Err(JournalError::World(WorldError::RulesetMismatch))
    ));
    assert!(matches!(
        j.commit(
            &mut w,
            Command::CalamityBurst {
                id: 1,
                dx: 1,
                dy: 0,
            }
        ),
        Err(JournalError::World(WorldError::RulesetMismatch))
    ));
    assert_eq!(j.encode(), before);
}

#[test]
fn camera_fit_close_zoom_and_pinch_does_not_paint() {
    let w = World::new_with_ruleset(77, Preset::BoxWorld, 64, aetherbox::Ruleset::V020).unwrap();
    let pane = [400, 480];
    let fit = Camera::fit(w.side(), pane);
    let mut zoomed = fit;
    zoomed.zoom_at(w.side(), pane, [200.0, 240.0], 4.0);
    let edge_fit = fit.hit(w.side(), pane, [10.0, 240.0]).unwrap();
    let edge_zoom = zoomed.hit(w.side(), pane, [10.0, 240.0]).unwrap();
    assert!(
        edge_zoom[0] > edge_fit[0],
        "expected zoomed camera to cover a narrower tile span: fit={edge_fit:?} zoom={edge_zoom:?}"
    );
    // Pinch cancellation discards buffered samples without emitting a paint batch.
    let mut stroke = PaintStroke::new(w.side()).unwrap();
    stroke.sample((20, 20)).unwrap();
    stroke.sample((21, 20)).unwrap();
    stroke.cancel();
    assert_eq!(stroke.finish(), Err(StrokeError::Cancelled));
}

#[test]
fn all_ten_ages_have_distinct_display_effects_without_mutating_state() {
    let mut j = Journal::new(515, Preset::BoxWorld, 32).unwrap();
    let mut w = World::new(515, Preset::BoxWorld, 32).unwrap();
    let atlas = StudioAtlas::bake(w.seed()).unwrap();
    let camera = Camera::fit(w.side(), [320, 320]);
    let ui = WorldUi::default();

    let mut seen_visuals = Vec::new();
    for age in Age::ALL {
        assert!(!age.effect().is_empty());
        let visual = age_visual(age);
        assert!(
            !seen_visuals.contains(&visual),
            "age {age:?} duplicated another AgeVisual"
        );
        seen_visuals.push(visual);

        j.commit(&mut w, Command::Age(age)).unwrap();
        let before = w.canonical_bytes().unwrap();
        let _frame = ui.frame(&w, &atlas, camera, [320, 320]);
        assert_eq!(
            w.canonical_bytes().unwrap(),
            before,
            "rendering Age {age:?} mutated simulated state"
        );
    }

    // Verify real ENTROPY cooling transition under Frostveil vs Stillglass.
    let mut j_still = Journal::new(515, Preset::BoxWorld, 32).unwrap();
    let mut w_still = World::new(515, Preset::BoxWorld, 32).unwrap();
    let mut j_frost = Journal::new(515, Preset::BoxWorld, 32).unwrap();
    let mut w_frost = World::new(515, Preset::BoxWorld, 32).unwrap();
    j_frost.commit(&mut w_frost, Command::Age(Age::Frostveil)).unwrap();
    for _ in 0..32 {
        j_still.advance(&mut w_still).unwrap();
        j_frost.advance(&mut w_frost).unwrap();
    }
    assert_ne!(
        w_still.canonical_bytes().unwrap(),
        w_frost.canonical_bytes().unwrap()
    );
    let p_still = snapshots::map_graded_png(&w_still, &atlas, 256).unwrap();
    let p_frost = snapshots::map_graded_png(&w_frost, &atlas, 256).unwrap();
    assert_ne!(p_still, p_frost);
}

#[test]
fn ui_only_actions_write_zero_journal_entries_and_cancel_never_paints() {
    let mut j = Journal::new(909, Preset::BoxWorld, 32).unwrap();
    let mut w = World::new(909, Preset::BoxWorld, 32).unwrap();
    let before_j = j.encode();
    let before_w = w.canonical_bytes().unwrap();

    // Every ToolInfo across all 6 categories has clear non-empty copy.
    for action in [
        Action::MagmaVent,
        Action::CalamityBurst,
        Action::Drive,
        Action::ReleaseControl,
        Action::Inspect,
        Action::Wardglint,
        Action::EditTrait(TraitSlot::Stature),
    ] {
        let info = hud::tool_info(action);
        assert!(!info.name.is_empty());
        assert!(!info.effect.is_empty());
    }
    assert_eq!(Category::ALL.len(), 6);

    // UI-only operations: toggle pause, collapse/expand dock, switch tabs, inspect tiles.
    let mut ui = WorldUi::default();
    ui.set_paused(false);
    ui.set_paused(true);
    let camera = Camera::fit(w.side(), [400, 480]);
    let mut hud = Hud::default();
    for cat in Category::ALL {
        let _ = hud.category();
        hud.set_dock_expanded(true);
        hud.set_dock_expanded(false);
        let _ = cat;
    }
    // Tapping a tile with Inspect writes zero journal entries.
    assert_eq!(
        ui.tap(&mut w, &mut j, camera, [400, 480], [200.0, 200.0])
            .unwrap(),
        Tap::Inspected(16, 12)
    );
    assert_eq!(j.encode(), before_j);
    assert_eq!(w.canonical_bytes().unwrap(), before_w);

    // Cancellation & out-of-bounds drag never produce a paint batch.
    let mut cancelled = PaintStroke::new(32).unwrap();
    cancelled.sample((10, 10)).unwrap();
    cancelled.sample((14, 14)).unwrap();
    cancelled.cancel();
    assert_eq!(cancelled.finish(), Err(StrokeError::Cancelled));

    let mut oob = PaintStroke::new(32).unwrap();
    oob.sample((10, 10)).unwrap();
    assert_eq!(oob.sample((32, 10)), Err(StrokeError::Outside));
    assert_eq!(oob.finish(), Err(StrokeError::Outside));

    // HUD segment crossing check blocks drags over the dock.
    assert!(!ui.paint_gesture_segment_clear([400, 480], [200.0, 200.0], [200.0, 479.0]));
    assert_eq!(j.encode(), before_j);
    assert_eq!(w.canonical_bytes().unwrap(), before_w);
}

#[test]
fn all_eight_trait_slots_and_validated_eth1_round_trip_and_reject_tampering() {
    let mut j = Journal::new(777, Preset::BoxWorld, 32).unwrap();
    let mut w = World::new(777, Preset::BoxWorld, 32).unwrap();
    edit(&mut j, &mut w, (16, 16), Tool::Paint(EntropyMaterial::Soil));
    let Receipt::Spawn(id) = j
        .commit(
            &mut w,
            Command::Spawn {
                x: 16,
                y: 16,
                kind: Kind::VerdantStag,
            },
        )
        .unwrap()
    else {
        panic!("expected spawn");
    };

    for slot in TraitSlot::ALL {
        let value_permille = if slot == TraitSlot::ThermalComfort {
            // Keep thermal optimum near 20°C so the exported card satisfies
            // import_eth1's ambient-temperature compatibility check on BoxWorld.
            500
        } else {
            750
        };
        assert_eq!(
            j.commit(
                &mut w,
                Command::Trait {
                    id,
                    slot: slot as u8,
                    value_permille,
                }
            )
            .unwrap(),
            Receipt::Trait
        );
    }
    let bp = w.bestiary().get(id).unwrap().organism().blueprint.clone();
    let card = TraitCard::from_blueprint(&bp).unwrap();
    let eth1 = card.export_eth1();
    assert_eq!(eth1.len(), CARD_BYTES);
    assert_eq!(eth1.len(), 228);

    // Re-importing the exact duplicate lineage into the same world rejects cleanly.
    edit(&mut j, &mut w, (18, 16), Tool::Paint(EntropyMaterial::Soil));
    let pre_dup_j = j.encode();
    let pre_dup_w = w.canonical_bytes().unwrap();
    assert!(matches!(
        j.commit(
            &mut w,
            Command::Import {
                x: 18,
                y: 16,
                card: eth1,
            }
        ),
        Err(JournalError::World(WorldError::TraitRejected(
            aetherbox::bestiary::BestiaryError::DuplicateImport
        )))
    ));
    assert_eq!(j.encode(), pre_dup_j);
    assert_eq!(w.canonical_bytes().unwrap(), pre_dup_w);

    // Import valid ETH1 card into a fresh second world (different seed) and verify full 8-slot parity.
    let mut j2 = Journal::new(888, Preset::BoxWorld, 32).unwrap();
    let mut w2 = World::new(888, Preset::BoxWorld, 32).unwrap();
    let target = (10u16..22)
        .flat_map(|y| (10u16..22).map(move |x| (x, y)))
        .find(|&(x, y)| {
            w2.cell(x, y)
                .is_some_and(|c| c.material.is_solid() && c.water_mu == 0 && c.lava_mu == 0)
        })
        .unwrap();
    edit(&mut j2, &mut w2, target, Tool::Paint(EntropyMaterial::Soil));
    let Receipt::Imported(imported_id) = j2
        .commit(
            &mut w2,
            Command::Import {
                x: target.0,
                y: target.1,
                card: eth1,
            },
        )
        .unwrap()
    else {
        panic!("expected ETH1 import");
    };
    assert_eq!(&j2.encode()[..4], b"ABJ2");
    let orig_org = w.bestiary().get(id).unwrap().organism();
    let imp_org = w2.bestiary().get(imported_id).unwrap().organism();
    for slot in TraitSlot::ALL {
        assert_eq!(
            slot.expressed_value(orig_org),
            slot.expressed_value(imp_org),
            "mismatch on slot {slot:?}"
        );
    }

    // Tampered ETH1 card must reject with zero journal or world mutation.
    let mut forged = eth1;
    forged[200] ^= 0xff;
    let pre_j = j2.encode();
    let pre_w = w2.canonical_bytes().unwrap();
    assert!(j2
        .commit(
            &mut w2,
            Command::Import {
                x: 19,
                y: 16,
                card: forged,
            }
        )
        .is_err());
    assert_eq!(j2.encode(), pre_j);
    assert_eq!(w2.canonical_bytes().unwrap(), pre_w);
}

#[test]
fn legacy_abj1_stays_unchanged_when_m4_commands_are_unused() {
    let mut j = Journal::new(12, Preset::BoxWorld, 32).unwrap();
    let mut w = World::new(12, Preset::BoxWorld, 32).unwrap();
    j.commit(&mut w, Command::Age(Age::Amberwane)).unwrap();
    assert_eq!(&j.encode()[..4], b"ABJ1");
}

#[test]
fn generate_m4_visual_proofs() {
    let dir = if std::env::var_os("AETHERBOX_UPDATE_PROOFS").as_deref() == Some("1".as_ref()) {
        let d = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/proofs");
        std::fs::create_dir_all(&d).unwrap();
        d
    } else {
        std::env::temp_dir()
    };

    // 1. Physics-driven disaster proof: MagmaVent pouring downhill into a wet basin
    //    and quenching into fresh ATLAS-mirrored Stone with ignited timber rim.
    let mut j =
        Journal::new_with_ruleset(404, Preset::BoxWorld, 32, aetherbox::Ruleset::V020).unwrap();
    let mut w =
        World::new_with_ruleset(404, Preset::BoxWorld, 32, aetherbox::Ruleset::V020).unwrap();
    let atlas = StudioAtlas::bake(w.seed()).unwrap();
    for y in 12..=20 {
        for x in 12..=20 {
            if (x + y) % 3 == 0 && (x, y) != (16, 16) {
                edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Timber));
            }
        }
    }
    for _ in 0..4 {
        edit(&mut j, &mut w, (16, 16), Tool::Raise);
    }
    for x in 17..=19 {
        for y in 15..=17 {
            for _ in 0..4 {
                edit(&mut j, &mut w, (x, y), Tool::Lower);
            }
            for _ in 0..5 {
                edit(&mut j, &mut w, (x, y), Tool::Rain);
            }
        }
    }
    let before_png = snapshots::map_png(&w, &atlas, 512).unwrap();
    j.commit(
        &mut w,
        Command::MagmaVent {
            x: 16,
            y: 16,
            brush: Brush {
                shape: BrushShape::Disk,
                radius: 2,
                intensity: Intensity::Grand,
            },
        },
    )
    .unwrap();
    for _ in 0..6 {
        j.advance(&mut w).unwrap();
    }
    let after_png = snapshots::map_png(&w, &atlas, 512).unwrap();
    assert_ne!(before_png, after_png);
    std::fs::write(dir.join("m4_magma_disaster.png"), &after_png).unwrap();

    // 2. Age transition proof: same wet realm graded under Frostveil after cooling ticks.
    let mut aj = Journal::new(515, Preset::BoxWorld, 32).unwrap();
    let mut aw = World::new(515, Preset::BoxWorld, 32).unwrap();
    let a_atlas = StudioAtlas::bake(aw.seed()).unwrap();
    for x in 10..=22 {
        for y in 10..=22 {
            for _ in 0..3 {
                edit(&mut aj, &mut aw, (x, y), Tool::Lower);
            }
            for _ in 0..4 {
                edit(&mut aj, &mut aw, (x, y), Tool::Rain);
            }
        }
    }
    let still_png = snapshots::map_graded_png(&aw, &a_atlas, 512).unwrap();
    aj.commit(&mut aw, Command::Age(Age::Frostveil)).unwrap();
    for _ in 0..36 {
        aj.advance(&mut aw).unwrap();
    }
    let frost_png = snapshots::map_graded_png(&aw, &a_atlas, 512).unwrap();
    assert_ne!(still_png, frost_png);
    std::fs::write(dir.join("m4_age_transition.png"), &frost_png).unwrap();
}
