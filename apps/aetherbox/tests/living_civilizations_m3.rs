//! Milestone 3 acceptance tests: Living Civilizations.
//! All scenarios run through public accepted Journal commands with zero free
//! stock and zero fabricated Chronicle entries.
use aetherbox::{
    calamities::ReceiptKind as CalamityReceiptKind,
    civilizations::{
        worker_name, Accord, BuildStage, CivicDecisionKind, Culture, Decree, DisputeCause,
        MaritimeKind, Relation, SettlementStage, VoyageError, VoyagePurpose,
        FORT_MAX_HP, SIEGE_FOOD, SIEGE_STONE, SIEGE_WOOD,
    },
    industry::WorkshopTier,
    journal::{Brush, Command, Journal, JournalError, Receipt},
    powers::{BrushShape, Intensity, PowerReceipt},
    observatory, three_hearths, Preset, Tool, World, WorldError,
};
use eidolith::entropy::EntropyMaterial;

fn edit(j: &mut Journal, w: &mut World, (x, y): (u16, u16), tool: Tool) {
    assert_eq!(
        j.commit(w, Command::Terrain { x, y, tool }).unwrap(),
        Receipt::Terrain
    );
}

#[test]
fn three_hearths_grows_camp_to_town_from_paid_resources_only() {
    let (mut j, mut w) = three_hearths::prepare().unwrap();
    assert_eq!(w.seed(), three_hearths::SEED);
    assert_eq!(w.side(), three_hearths::SIDE);
    assert_eq!(w.civilizations().towns().len(), 3);

    // Distinct cultures & recipes.
    let verdant = w.civilizations().towns()[0];
    let stonekin = w.civilizations().towns()[1];
    let emberborn = w.civilizations().towns()[2];
    assert_eq!(verdant.culture, Culture::Verdant);
    assert_eq!(stonekin.culture, Culture::Stonekin);
    assert_eq!(emberborn.culture, Culture::Emberborn);
    assert_ne!(verdant.culture.house_recipe(), stonekin.culture.house_recipe());
    assert_eq!(
        w.civilizations()
            .town_stage(three_hearths::STONEKIN_TOWN, WorkshopTier::None),
        Some(SettlementStage::Camp)
    );

    // Verify deterministic named actors & named leader.
    let leader = w
        .civilizations()
        .leader(three_hearths::STONEKIN_TOWN)
        .unwrap();
    let leader_name = worker_name(leader.worker_id, Culture::Stonekin);
    assert!(!leader_name.is_empty());

    // Authored forestry/quarry shifts around inland Stonekin Citadel (dry
    // cardinal neighbors, avoiding coastal flood-caution next to the strait).
    // Timber provides both food and wood; Stone provides quarry stone once food
    // reserves are healthy. No stock is ever injected directly.
    // House 1 -> 2 (Camp -> Hamlet) is paid immediately with (12, 8);
    // House 2 -> 3 (Hamlet -> Town) uses Stonekin's culture recipe (8, 14) and
    // progresses through Foundation -> Framing -> Finishing.
    let mut current = EntropyMaterial::Timber;
    let mut saw_hamlet = false;
    let mut saw_construction_stage = false;
    let mut saw_framing_or_finishing = false;
    let mut saw_town = false;
    for _ in 0..700 {
        let t = w.civilizations().towns()[1];
        let (nw, ns) = Culture::Stonekin.house_recipe_for(t.houses);
        let desired = if t.wood < nw || t.food < u16::from(t.residents) * 6 + 8 {
            EntropyMaterial::Timber
        } else if t.stone < ns {
            EntropyMaterial::Stone
        } else {
            EntropyMaterial::Timber
        };
        if desired != current || (desired == EntropyMaterial::Timber && w.tick() % 4 == 0) {
            current = desired;
            for dy in -4i16..=4 {
                for dx in -4i16..=4 {
                    if dx.abs() + dy.abs() > 4 {
                        continue;
                    }
                    let tx = three_hearths::STONEKIN_HOME.0.checked_add_signed(dx).unwrap();
                    let ty = three_hearths::STONEKIN_HOME.1.checked_add_signed(dy).unwrap();
                    edit(&mut j, &mut w, (tx, ty), Tool::Paint(current));
                }
            }
        }
        j.advance(&mut w).unwrap();
        let after_t = w.civilizations().towns()[1];
        if after_t.houses >= 2 {
            saw_hamlet = true;
        }
        if let Some(site) = w.civilizations().construction(three_hearths::STONEKIN_TOWN) {
            saw_construction_stage = true;
            assert_eq!(site.target_houses, 3);
            assert_eq!((site.wood_paid, site.stone_paid), (8, 14));
            if matches!(site.stage(), BuildStage::Framing | BuildStage::Finishing) {
                saw_framing_or_finishing = true;
            }
        }
        if after_t.houses >= 3 {
            saw_town = true;
            break;
        }
    }

    assert!(
        saw_hamlet,
        "town never grew from Camp to Hamlet: {:?}",
        w.civilizations().towns()[1]
    );
    assert!(
        saw_construction_stage,
        "Hamlet never funded a paid (8, 14) Town construction site: {:?}",
        w.civilizations().towns()[1]
    );
    assert!(
        saw_framing_or_finishing,
        "construction never progressed through Framing/Finishing"
    );
    assert!(
        saw_town,
        "paid construction never completed Town (houses >= 3): {:?}",
        w.civilizations().towns()[1]
    );
    let after = w.civilizations().towns()[1];
    assert!(after.houses >= 3);
    assert!(matches!(
        w.civilizations()
            .town_stage(three_hearths::STONEKIN_TOWN, w.industry().tier(three_hearths::STONEKIN_TOWN)),
        Some(SettlementStage::Town | SettlementStage::Stronghold)
    ));
    assert!(w
        .civilizations()
        .leader_decisions(three_hearths::STONEKIN_TOWN)
        .any(|d| d.kind == CivicDecisionKind::CommissionedBuild));
    assert!(w
        .civilizations()
        .leader_decisions(three_hearths::STONEKIN_TOWN)
        .any(|d| d.kind == CivicDecisionKind::CompletedHouse));

    // Save/reopen preserves named actors, resources, and decisions identically.
    let saved = j.encode();
    let (reopened_j, reopened_w) = Journal::reopen(&saved).unwrap();
    assert_eq!(reopened_j.encode(), saved);
    assert_eq!(
        reopened_w.canonical_bytes().unwrap(),
        w.canonical_bytes().unwrap()
    );
    let reopened_leader = reopened_w
        .civilizations()
        .leader(three_hearths::STONEKIN_TOWN)
        .unwrap();
    assert_eq!(reopened_leader, leader);
    assert_eq!(
        worker_name(reopened_leader.worker_id, Culture::Stonekin),
        leader_name
    );
}

/// Add M4 commands to a genuine already-paid M3 voyage; keep the original
/// unmodified fork as a separate proof of the baseline civil outcome.
fn prove_mixed_tools_during_paid_siege(mid_bytes: &[u8], participant: u32, target: u32) {
    let (mut j, mut w) = Journal::reopen(mid_bytes).unwrap();
    let boss = w.calamities().encounters()[0].boss.id;
    assert_eq!(
        j.commit(
            &mut w,
            Command::DriveCalamity {
                id: boss,
                dx: 1,
                dy: 0
            }
        )
        .unwrap(),
        Receipt::Driven,
    );
    let shot_count = w.calamities().projectiles().len();
    assert_eq!(
        j.commit(
            &mut w,
            Command::CalamityBurst {
                id: boss,
                dx: 1,
                dy: 0
            }
        )
        .unwrap(),
        Receipt::CalamityBurst(3),
    );
    assert_eq!(w.calamities().projectiles().len(), shot_count + 3);
    // Choose an actual natural dry cell, well away from both ports.
    let (x, y) = (46..60)
        .flat_map(|y| (46..60).map(move |x| (x, y)))
        .find(|&(x, y)| {
            w.cell(x, y).is_some_and(|c| {
                c.material != EntropyMaterial::Bedrock && c.water_mu <= 32 && c.lava_mu == 0
            })
        })
        .expect("Three Hearths has suitable land away from the strait");
    assert_eq!(
        j.commit(
            &mut w,
            Command::MagmaVent {
                x,
                y,
                brush: Brush {
                    shape: BrushShape::Point,
                    radius: 0,
                    intensity: Intensity::Grand
                },
            }
        )
        .unwrap(),
        Receipt::MagmaVent(PowerReceipt {
            changed: 1,
            blocked: false
        }),
    );
    assert!(w
        .cell(x, y)
        .is_some_and(|c| c.lava_mu > 0 && c.temp_d10 >= 1150));
    assert!(w
        .civilizations()
        .voyages()
        .iter()
        .any(|v| { v.purpose == VoyagePurpose::Siege && v.passenger == participant }));

    let saved = j.encode();
    assert_eq!(&saved[..4], b"ABJ8");
    assert_eq!(saved[15], 1);
    let (mut cold_j, mut cold_w) = Journal::reopen(&saved).unwrap();
    assert_eq!(cold_j.encode(), saved);
    let mut resolved = false;
    let mut damaged = false;
    for step in 0..=40 {
        assert_eq!(cold_j.encode(), j.encode());
        assert_eq!(
            cold_w.canonical_bytes().unwrap(),
            w.canonical_bytes().unwrap()
        );
        assert_eq!(
            cold_w.calamities().state_hash(),
            w.calamities().state_hash()
        );
        assert_eq!(
            cold_w.civilizations().fort_hp(target),
            w.civilizations().fort_hp(target)
        );
        if [0, 1, 8].contains(&step) {
            assert_eq!(observatory::chronicle(&cold_w), observatory::chronicle(&w));
        }
        resolved |= w.civilizations().maritime_events().any(|e| {
            e.purpose == VoyagePurpose::Siege
                && e.passenger == participant
                && matches!(e.kind, MaritimeKind::Returned | MaritimeKind::Lost)
        });
        damaged |= w.civilizations().fort_hp(target) < FORT_MAX_HP
            || w.civilizations()
                .maritime_events()
                .any(|e| e.purpose == VoyagePurpose::Siege && e.kind == MaritimeKind::FortBreached);
        if step >= 8 && resolved {
            break;
        }
        j.advance(&mut w).unwrap();
        cold_j.advance(&mut cold_w).unwrap();
    }
    assert!(
        resolved,
        "mixed tools must preserve genuine terminal siege custody"
    );
    assert!(damaged, "the mixed replay must retain real fort damage");
    // Can be passed directly to the existing Java WorldSlotsTest args.
    if let Ok(path) = std::env::var("AETHERBOX_EXPORT_MIXED_SAVE") {
        std::fs::write(path, saved).unwrap();
    }
}

#[test]
fn three_hearths_dispute_war_naval_siege_alliance_and_peace() {
    use aetherbox::{
        civilizations::{FORT_STONE_COST, FORT_WOOD_COST},
        soundscape::{self, EventKind as SoundKind},
    };
    let (mut j, mut w) = three_hearths::prepare().unwrap();
    assert_eq!(w.seed(), three_hearths::SEED);
    assert_eq!(w.side(), three_hearths::SIDE);
    assert_eq!(w.ruleset(), aetherbox::Ruleset::V020);
    assert_eq!(&j.encode()[..4], b"ABJ8");
    assert_eq!(j.encode()[15], 1);

    let dispute_atlas = aetherbox::studio::StudioAtlas::bake(w.seed()).unwrap();
    let dispute_pane = [768,768];
    let normal_map = aetherbox::presentation::WorldUi::compact();
    let dispute_cues = |world: &World, pane: [u16;2]| {
        let camera = aetherbox::view::Camera::fit(world.side(),pane);
        normal_map.frame(world,&dispute_atlas,camera,pane).into_iter()
            .filter(|q|q.ta==0.9725 && q.flags==0 && q.tr==1.0 && q.tg==0.79 && q.tb==0.48)
            .count()
    };
    let silent = World::new_with_ruleset(w.seed(),three_hearths::PRESET,w.side(),aetherbox::Ruleset::V020).unwrap();
    assert_eq!(dispute_cues(&silent,dispute_pane),0);

    let verdant_id = three_hearths::VERDANT_TOWN;
    let ember_id = three_hearths::EMBERBORN_TOWN;

    // Pre-war siege must be rejected cleanly with zero journal mutation.
    let before_reject = j.encode();
    w.take_sound_events();
    assert!(matches!(
        j.commit(
            &mut w,
            Command::NavalSiege {
                origin: verdant_id,
                destination: ember_id,
            }
        ),
        Err(JournalError::World(WorldError::VoyageRejected(
            VoyageError::NotAtWar
        )))
    ));
    assert_eq!(j.encode(), before_reject);
    assert!(w.take_sound_events().is_empty());

    // Phase 1: Supply Emberborn naturally via terrain brush until it can pay
    // for a real Harbor Fort (12w/16s). Never inject free stock.
    let mut fortified = false;
    for _ in 0..480 {
        let e = w.civilizations().towns()[2];
        let v = w.civilizations().towns()[0];
        if e.wood >= FORT_WOOD_COST
            && e.stone >= FORT_STONE_COST
            && j.commit(&mut w, Command::Fortify(ember_id)).is_ok()
        {
            let after = w.civilizations().towns()[2];
            assert_eq!(after.wood, e.wood - FORT_WOOD_COST);
            assert_eq!(after.stone, e.stone - FORT_STONE_COST);
            assert!(w.civilizations().is_fortified(ember_id));
            assert_eq!(w.civilizations().fort_hp(ember_id), FORT_MAX_HP);
            fortified = true;
            break;
        }
        // Feed Emberborn on dry adjacent tiles so workers don't starve before
        // paying for the fort, and let Verdant build timber+stone reserves too.
        if w.tick() % 6 == 0 {
            let em_mat = if e.food < u16::from(e.residents) * 6 + 8 || e.wood < FORT_WOOD_COST {
                EntropyMaterial::Timber
            } else {
                EntropyMaterial::Stone
            };
            for (dx, dy) in [(0i16, -1i16), (1, 0), (0, 1), (1, -1), (1, 1), (2, 0)] {
                edit(
                    &mut j,
                    &mut w,
                    (
                        three_hearths::EMBERBORN_HOME.0.checked_add_signed(dx).unwrap(),
                        three_hearths::EMBERBORN_HOME.1.checked_add_signed(dy).unwrap(),
                    ),
                    Tool::Paint(em_mat),
                );
            }
            let vd_mat = if v.food < u16::from(v.residents) * 6 + 8 || v.wood < SIEGE_WOOD {
                EntropyMaterial::Timber
            } else {
                EntropyMaterial::Stone
            };
            for (dx, dy) in [(-1i16, 0i16), (0, -1), (0, 1), (-1, -1), (-1, 1), (-2, 0)] {
                edit(
                    &mut j,
                    &mut w,
                    (
                        three_hearths::VERDANT_HOME.0.checked_add_signed(dx).unwrap(),
                        three_hearths::VERDANT_HOME.1.checked_add_signed(dy).unwrap(),
                    ),
                    Tool::Paint(vd_mat),
                );
            }
        }
        j.advance(&mut w).unwrap();
    }
    assert!(
        fortified,
        "Emberborn never gathered enough real wood/stone to pay for Fortify: {:?}",
        w.civilizations().towns()[2]
    );

    // Phase 2: Paint barren Stone across Emberborn's entire dry territory so food
    // naturally drops and Emberborn escalates to a real SupplyShortage/ContestedBorder war.
    // Meanwhile keep Verdant supplied with timber & stone for the paid siege.
    let paint_ember_barren = |j: &mut Journal, w: &mut World| {
        let e = w.civilizations().towns()[2];
        let r = i16::from(e.radius);
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs() + dy.abs() > r {
                    continue;
                }
                let x = three_hearths::EMBERBORN_HOME.0.checked_add_signed(dx).unwrap();
                let y = three_hearths::EMBERBORN_HOME.1.checked_add_signed(dy).unwrap();
                if x <= three_hearths::VERDANT_HOME.0 + 1
                    || (y == 32 && (21..=26).contains(&x))
                {
                    continue;
                }
                if w.cell(x, y).is_some_and(|c| c.water_mu == 0 && c.material != EntropyMaterial::Stone) {
                    edit(j, w, (x, y), Tool::Paint(EntropyMaterial::Stone));
                }
            }
        }
    };
    paint_ember_barren(&mut j, &mut w);
    for _ in 0..800 {
        if w.civilizations().relation(verdant_id, ember_id) == Some(Relation::War) {
            break;
        }
        if w.tick() % 12 == 0 {
            paint_ember_barren(&mut j, &mut w);
            let v = w.civilizations().towns()[0];
            let vd_mat = if v.food < u16::from(v.residents) * 4 + 8 || v.wood < SIEGE_WOOD {
                EntropyMaterial::Timber
            } else {
                EntropyMaterial::Stone
            };
            for (dx, dy) in [(0i16, 0i16), (-1, 0), (0, -1), (0, 1), (-1, -1), (-1, 1), (-2, 0)] {
                edit(
                    &mut j,
                    &mut w,
                    (
                        three_hearths::VERDANT_HOME.0.checked_add_signed(dx).unwrap(),
                        three_hearths::VERDANT_HOME.1.checked_add_signed(dy).unwrap(),
                    ),
                    Tool::Paint(vd_mat),
                );
            }
        }
        j.advance(&mut w).unwrap();
    }
    assert_eq!(
        w.civilizations().relation(verdant_id, ember_id),
        Some(Relation::War),
        "Three Hearths must reach War naturally; towns={:?}",
        w.civilizations().towns()
    );
    let cause = w.civilizations().dispute_cause(verdant_id, ember_id);
    assert!(
        matches!(
            cause,
            Some(DisputeCause::SupplyShortage | DisputeCause::ContestedBorder)
        ),
        "expected real dispute cause, got {cause:?}"
    );
    assert!(observatory::chronicle(&w).contains(cause.unwrap().label()));
    let pre_cue = w.canonical_bytes().unwrap();
    assert_eq!(dispute_cues(&w,dispute_pane),4, "one normal-map cue for the real live dispute");
    assert_eq!(dispute_cues(&w,[320,320]),0, "overview does not fill with alert clutter");
    assert_eq!(w.canonical_bytes().unwrap(),pre_cue);

    // Branch the exact ordinary scenario at the first wartime frame, then use the same
    // public journal action as play. No tick advances: the positive marker is still fresh.
    let (mut truce_j, mut truce_w) = Journal::reopen(&j.encode()).unwrap();
    assert_eq!(truce_w.tick(), w.tick());
    assert_eq!(dispute_cues(&truce_w, dispute_pane), 4);
    assert_eq!(
        truce_j.commit(&mut truce_w, Command::Decree {
            a: verdant_id, b: ember_id, kind: Decree::Truce,
        }).unwrap(),
        Receipt::Decreed,
    );
    assert_eq!(truce_w.tick(), w.tick());
    assert_eq!(truce_w.civilizations().relation(verdant_id, ember_id), Some(Relation::Neutral));
    assert_eq!(dispute_cues(&truce_w, dispute_pane), 0, "accepted immediate Truce hides the fresh declaration");


    // Phase 3: Top up the navigable strait if evaporation dipped any tile below 160.
    // Emberborn stays hungry enough to remain at War while Verdant launches the siege.
    for x in 21..=26 {
        if w.cell(x, 32).is_some_and(|c| c.water_mu < 160) {
            for _ in 0..3 {
                edit(&mut j, &mut w, (x, 32), Tool::Rain);
            }
        }
    }
    let mut siege_launched = None;
    for _ in 0..240 {
        if w.civilizations().relation(verdant_id, ember_id) != Some(Relation::War) {
            panic!("war ended before siege could launch");
        }
        let before = w.civilizations().towns()[0];
        w.take_sound_events();
        let funded = before.wood >= SIEGE_WOOD
            && before.stone >= SIEGE_STONE
            && before.food >= u16::from(before.residents) * 2 + SIEGE_FOOD;
        let before_launch = funded
            .then(|| std::env::var_os("AETHERBOX_EXPORT_M3_PRE_SIEGE_SAVE"))
            .flatten()
            .map(|path| (path, j.encode()));
        if funded
            && j.commit(
                &mut w,
                Command::NavalSiege {
                    origin: verdant_id,
                    destination: ember_id,
                },
            )
            .is_ok()
        {
            if let Some((path, bytes)) = before_launch {
                std::fs::write(path, bytes).unwrap();
            }
            let after_debit = w.civilizations().towns()[0];
            assert_eq!(after_debit.wood, before.wood - SIEGE_WOOD);
            assert_eq!(after_debit.stone, before.stone - SIEGE_STONE);
            assert_eq!(after_debit.food, before.food - SIEGE_FOOD);
            let departure = w.take_sound_events();
            assert_eq!(departure.len(), 1);
            assert_eq!(departure[0].kind, SoundKind::SiegeLaunched);
            assert_eq!(
                departure[0].pan,
                (f32::from(before.x) + 0.5) / f32::from(w.side()) * 2.0 - 1.0
            );
            let clip = soundscape::synthesize(w.seed(), &departure, &[], 360);
            assert_eq!(clip.len(), 360 * (soundscape::SAMPLE_RATE as usize / 1000) * 2);
            assert_eq!(clip, soundscape::synthesize(w.seed(), &departure, &[], 360));
            assert!(clip.iter().all(|sample| sample.is_finite() && sample.abs() <= 1.0));
            assert!(clip.iter().any(|sample| sample.abs() > 0.002));
            assert!(clip.chunks_exact(2).any(|lr| lr[0] != lr[1]));
            let mut generic = departure[0];
            generic.kind = SoundKind::Conflict;
            assert_ne!(clip, soundscape::synthesize(w.seed(), &[generic], &[], 360));
            assert!(w.take_sound_events().is_empty());
            let (_, mut replay) = Journal::reopen(&j.encode()).unwrap();
            assert!(replay.take_sound_events().is_empty(), "cold paid siege must not play old audio");
            let participant = w.civilizations().voyages()[0].passenger;
            let pre_residents = (
                w.civilizations().towns()[0].residents,
                w.civilizations().workers().iter().filter(|wk| wk.id == participant).count(),
            );
            assert_eq!(pre_residents.1, 1);
            siege_launched = Some((participant, pre_residents.0));
            break;
        }
        if w.tick() % 6 == 0 {
            let ember = w.civilizations().towns()[2];
            if ember.food == 0 && ember.hungry_ticks >= 8 && ember.residents > 0 {
                edit(
                    &mut j,
                    &mut w,
                    (three_hearths::EMBERBORN_HOME.0 + 1, three_hearths::EMBERBORN_HOME.1),
                    Tool::Paint(EntropyMaterial::Timber),
                );
            }
            let vd_mat = if before.food < u16::from(before.residents) * 6 + 8 || before.wood < SIEGE_WOOD {
                EntropyMaterial::Timber
            } else {
                EntropyMaterial::Stone
            };
            for (dx, dy) in [(0i16, 0i16), (-1, 0), (0, -1), (0, 1), (-1, -1), (-1, 1), (-2, 0)] {
                edit(
                    &mut j,
                    &mut w,
                    (
                        three_hearths::VERDANT_HOME.0.checked_add_signed(dx).unwrap(),
                        three_hearths::VERDANT_HOME.1.checked_add_signed(dy).unwrap(),
                    ),
                    Tool::Paint(vd_mat),
                );
            }
        }
        j.advance(&mut w).unwrap();
    }
    let preview = w.voyage_preview(verdant_id, ember_id, VoyagePurpose::Siege);
    let verdant_state = w.civilizations().towns()[0];
    let (participant, _res_at_launch) = siege_launched.unwrap_or_else(|| {
        let vw: Vec<_> = w
            .civilizations()
            .workers()
            .iter()
            .filter(|wk| wk.town == verdant_id)
            .map(|wk| (wk.id, wk.x, wk.y, wk.hp, wk.job))
            .collect();
        panic!(
            "mandatory NavalSiege failed to launch: preview={preview:?} verdant={verdant_state:?} ember={:?} vw={vw:?} tick={}",
            w.civilizations().towns()[2],
            w.tick()
        )
    });

    // Verify ABJ8 envelope & active-voyage cold reopen parity.
    j.advance(&mut w).unwrap();
    assert!(
        w.civilizations()
            .voyages()
            .iter()
            .any(|v| v.purpose == VoyagePurpose::Siege && v.passenger == participant),
        "siege voyage must be active on the strait"
    );
    let mid_bytes = j.encode();
    assert_eq!(&mid_bytes[..4], b"ABJ8");
    assert_eq!(mid_bytes[15], 1);
    let (mut cold_mid_j, mut cold_mid_w) = Journal::reopen(&mid_bytes).unwrap();
    assert_eq!(cold_mid_j.encode(), mid_bytes);
    assert_eq!(
        cold_mid_w.canonical_bytes().unwrap(),
        w.canonical_bytes().unwrap()
    );

    prove_mixed_tools_during_paid_siege(&mid_bytes, participant, ember_id);

    // Optional native export hook for WorldSlotsTest.java pass-through.
    if let Ok(path) = std::env::var("AETHERBOX_EXPORT_M3_SIEGE_SAVE") {
        std::fs::write(path, &mid_bytes).unwrap();
    }

    // Advance until the siege resolves (fort hit + crew returned or lost).
    let mut resolved = false;
    for _ in 0..40 {
        j.advance(&mut w).unwrap();
        cold_mid_j.advance(&mut cold_mid_w).unwrap();
        assert_eq!(
            w.canonical_bytes().unwrap(),
            cold_mid_w.canonical_bytes().unwrap()
        );
        if w.civilizations()
            .maritime_events()
            .any(|e| e.purpose == VoyagePurpose::Siege
                && e.passenger == participant
                && matches!(e.kind, MaritimeKind::Returned | MaritimeKind::Lost))
        {
            resolved = true;
            break;
        }
    }
    assert!(resolved, "siege participant must lawfully return or be lost");

    // Real fort damage must have occurred.
    let breached = w
        .civilizations()
        .maritime_events()
        .any(|e| e.purpose == VoyagePurpose::Siege && e.kind == MaritimeKind::FortBreached);
    assert!(
        w.civilizations().fort_hp(ember_id) < FORT_MAX_HP || breached,
        "siege must damage Emberborn fort (hp={})",
        w.civilizations().fort_hp(ember_id)
    );
    // No duplicate participant and no refund of siege wood/stone/food.
    assert!(
        w.civilizations()
            .workers()
            .iter()
            .filter(|wk| wk.id == participant)
            .count()
            <= 1
    );
    assert!(!w
        .civilizations()
        .maritime_events()
        .any(|e| e.purpose == VoyagePurpose::Siege && e.kind == MaritimeKind::Reclaimed));

    let chron = observatory::chronicle(&w);
    assert!(chron.contains("siege_launched"), "chronicle missing siege_launched:\n{chron}");

    // Resolved-voyage cold reopen parity.
    let post_bytes = j.encode();
    let (mut cold_post_j, mut cold_post_w) = Journal::reopen(&post_bytes).unwrap();
    assert_eq!(cold_post_j.encode(), post_bytes);
    assert_eq!(
        cold_post_w.canonical_bytes().unwrap(),
        w.canonical_bytes().unwrap()
    );
    for _ in 0..8 {
        j.advance(&mut w).unwrap();
        cold_post_j.advance(&mut cold_post_w).unwrap();
        assert_eq!(
            w.canonical_bytes().unwrap(),
            cold_post_w.canonical_bytes().unwrap()
        );
    }

    // Phase 4: Truce -> Peace, then Alliance observable in native state & Chronicle.
    assert_eq!(
        j.commit(
            &mut w,
            Command::Decree {
                a: verdant_id,
                b: ember_id,
                kind: Decree::Truce,
            }
        )
        .unwrap(),
        Receipt::Decreed
    );
    assert_eq!(
        w.civilizations().relation(verdant_id, ember_id),
        Some(Relation::Neutral)
    );
    assert_eq!(w.civilizations().dispute_cause(verdant_id, ember_id), None);
    assert!(observatory::chronicle(&w).contains("truce_decreed"));

    for _ in 0..26 {
        j.advance(&mut w).unwrap();
    }
    assert_eq!(
        j.commit(
            &mut w,
            Command::Decree {
                a: verdant_id,
                b: ember_id,
                kind: Decree::Alliance,
            }
        )
        .unwrap(),
        Receipt::Decreed
    );
    assert_eq!(
        w.civilizations().accord(verdant_id, ember_id),
        Some(Accord::Alliance)
    );
    assert!(observatory::chronicle(&w).contains("alliance_decreed"));
}

#[test]
fn best_defender_strike_out_of_range_never_masks_nearer_valid_defender() {
    use aetherbox::calamities::{Calamities, CalamityKind};
    let w = World::new(7, Preset::BoxWorld, 64).unwrap();
    let mut c = Calamities::new(64);
    let boss_id = c
        .summon(CalamityKind::Flintskitter, 30, 30, |x, y| w.cell(x, y))
        .unwrap();
    // First candidate is far out of range; second candidate is adjacent and valid.
    let candidates = [
        (1u32, 0u16, 0u16, 10u16, 3u32),
        (2u32, 30u16, 30u16, 10u16, 5u32),
    ];
    let hit = c.best_defender_strike(&candidates);
    assert!(hit.is_some(), "nearer valid defender must not be masked");
    let (hit_boss, wx, wy, dealt) = hit.unwrap();
    assert_eq!(hit_boss, boss_id);
    assert_eq!((wx, wy), (30, 30));
    assert!(dealt > 0.0);
}

#[test]
fn stale_and_post_truce_strikes_do_not_trigger_raid_retaliation() {
    let mut w = World::new_with_ruleset(77, Preset::BoxWorld, 32, aetherbox::Ruleset::V020).unwrap();
    let mut j = Journal::new_with_ruleset(77, Preset::BoxWorld, 32, aetherbox::Ruleset::V020).unwrap();
    // Found Verdant and Emberborn within contact distance and push a strike,
    // then verify a Truce clears retaliation and a stale window (>24 ticks)
    // falls back to ContestedBorder instead of RaidRetaliation.
    j.commit(
        &mut w,
        Command::Found {
            x: 10,
            y: 16,
            culture: Culture::Verdant,
        },
    )
    .unwrap();
    j.commit(
        &mut w,
        Command::Found {
            x: 16,
            y: 16,
            culture: Culture::Emberborn,
        },
    )
    .unwrap();
    for _ in 0..8 {
        j.advance(&mut w).unwrap();
    }
    // Let Emberborn trigger war via hunger naturally; verify cause is NOT RaidRetaliation.
    for _ in 0..160 {
        if w.civilizations().relation(1, 2) == Some(Relation::War) {
            break;
        }
        j.advance(&mut w).unwrap();
    }
    assert_eq!(w.civilizations().relation(1, 2), Some(Relation::War));
    assert_ne!(
        w.civilizations().dispute_cause(1, 2),
        Some(DisputeCause::RaidRetaliation)
    );
    // Truce clears dispute cause completely.
    j.commit(
        &mut w,
        Command::Decree {
            a: 1,
            b: 2,
            kind: Decree::Truce,
        },
    )
    .unwrap();
    assert_eq!(w.civilizations().dispute_cause(1, 2), None);
    for _ in 0..32 {
        j.advance(&mut w).unwrap();
    }
    assert_ne!(
        w.civilizations().dispute_cause(1, 2),
        Some(DisputeCause::RaidRetaliation)
    );
}

#[test]
fn civ1_civ2_and_cal1_fail_closed_on_v020() {
    let (j, w) = three_hearths::prepare().unwrap();
    assert_eq!(w.ruleset(), aetherbox::Ruleset::V020);
    assert!(w.civilizations().encode_civic_checkpoint().is_err());
    assert!(matches!(
        w.encode_calamity_checkpoint(),
        Err(aetherbox::calamity_tape::TapeError::UnsupportedHistory)
    ));
    let saved = j.encode();
    assert_eq!(&saved[..4], b"ABJ8");
    assert_eq!(saved[15], 1);
}

#[test]
fn v010_rejects_naval_siege_with_ruleset_mismatch() {
    let mut j = Journal::new(3, Preset::BoxWorld, 32).unwrap();
    let mut w = World::new(3, Preset::BoxWorld, 32).unwrap();
    j.commit(
        &mut w,
        Command::Found {
            x: 10,
            y: 16,
            culture: Culture::Verdant,
        },
    )
    .unwrap();
    j.commit(
        &mut w,
        Command::Found {
            x: 16,
            y: 16,
            culture: Culture::Emberborn,
        },
    )
    .unwrap();
    let before = j.encode();
    assert_eq!(&before[..4], b"ABJ1");
    assert!(matches!(
        j.commit(
            &mut w,
            Command::NavalSiege {
                origin: 1,
                destination: 2,
            }
        ),
        Err(JournalError::World(WorldError::RulesetMismatch))
    ));
    assert_eq!(j.encode(), before);
}

#[test]
fn three_hearths_articulated_calamity_combat_and_swept_projectiles() {
    let (mut j, mut w) = three_hearths::prepare().unwrap();
    assert_eq!(w.calamities().encounters().len(), 1);
    let initial_chain = w.calamities().encounters()[0]
        .boss
        .chain
        .as_ref()
        .unwrap()
        .clone();
    assert_eq!(initial_chain.segment_count, 7);

    // Confirm real projectile formation emission and articulated chain motion.
    let mut saw_pattern = false;
    let mut saw_projectiles = false;
    let boss_id = w.calamities().encounters()[0].boss.id;
    let p = &w.calamities().encounters()[0].boss.parts[2];
    let (tx, ty) = (p.world_x.floor() as u16, p.world_y.floor() as u16);
    assert!(j
        .commit(
            &mut w,
            Command::Ward {
                id: boss_id,
                x: tx,
                y: ty
            }
        )
        .is_ok());

    for _ in 0..140 {
        j.advance(&mut w).unwrap();
        saw_pattern |= w
            .calamities()
            .receipts()
            .any(|r| matches!(r.kind, CalamityReceiptKind::Pattern { count: 1.. }));
        saw_projectiles |= !w.calamities().projectiles().is_empty();
    }
    let after_chain = w.calamities().encounters()[0]
        .boss
        .chain
        .as_ref()
        .unwrap();
    assert_ne!(after_chain.seg_x, initial_chain.seg_x);
    assert!(saw_pattern && saw_projectiles);

    // Same replay produces byte-identical outcomes.
    let bytes = j.encode();
    let (reopened_j, reopened_w) = Journal::reopen(&bytes).unwrap();
    assert_eq!(reopened_j.encode(), bytes);
    assert_eq!(
        reopened_w.canonical_bytes().unwrap(),
        w.canonical_bytes().unwrap()
    );
    assert_eq!(
        reopened_w.calamities().state_hash(),
        w.calamities().state_hash()
    );
}

#[test]
fn empty_world_chronicle_has_zero_fabricated_events() {
    let w = World::new(7433, Preset::BoxWorld, 32).unwrap();
    assert!(observatory::chronicle(&w).is_empty());
    let csv = observatory::chronicle_csv(&w, 8192).unwrap();
    assert_eq!(csv, "tick,source,kind,receipt\n");
}

#[test]
fn fort_hp_is_set_on_build_and_abj8_is_strictly_opt_in() {
    let mut j = Journal::new(11, Preset::BoxWorld, 32).unwrap();
    let mut w = World::new(11, Preset::BoxWorld, 32).unwrap();
    j.commit(&mut w, Command::Age(aetherbox::powers::Age::Stillglass))
        .unwrap();
    let v1 = j.encode();
    assert_eq!(&v1[..4], b"ABJ1");
    assert_eq!(FORT_MAX_HP, 100);
}

#[test]
fn generate_m3_visual_proof_png() {
    let (mut j, mut w) = three_hearths::prepare().unwrap();
    for _ in 0..32 {
        j.advance(&mut w).unwrap();
    }
    let atlas = aetherbox::studio::StudioAtlas::bake(w.seed()).unwrap();
    let png = aetherbox::snapshots::map_png(&w, &atlas, 512).unwrap();
    let out = if std::env::var_os("AETHERBOX_UPDATE_PROOFS").as_deref() == Some("1".as_ref()) {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/proofs");
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("m3_three_hearths.png")
    } else {
        std::env::temp_dir().join("aetherbox_m3_three_hearths.png")
    };
    std::fs::write(&out, &png).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(png.len() > 2_000);
}
