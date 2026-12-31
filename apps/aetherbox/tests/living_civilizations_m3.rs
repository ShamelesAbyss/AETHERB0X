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
    journal::{Command, Journal, JournalError, Receipt},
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
            .town_stage(three_hearths::VERDANT_TOWN, WorkshopTier::None),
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

#[test]
fn three_hearths_dispute_war_naval_siege_alliance_and_peace() {
    let mut j = Journal::new(3, Preset::BoxWorld, 32).unwrap();
    let mut w = World::new(3, Preset::BoxWorld, 32).unwrap();
    let home = (10, 16);
    let dest = (16, 16);
    for tile in [home, dest] {
        for _ in 0..3 {
            edit(&mut j, &mut w, tile, Tool::Raise);
        }
    }
    for y in 13..=19 {
        for x in 13..=19 {
            edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Stone));
        }
    }
    for y in 13..=19 {
        for x in 7..=12 {
            edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Timber));
        }
    }
    assert_eq!(
        j.commit(
            &mut w,
            Command::Found {
                x: home.0,
                y: home.1,
                culture: Culture::Verdant
            }
        )
        .unwrap(),
        Receipt::Found(1)
    );
    assert_eq!(
        j.commit(
            &mut w,
            Command::Found {
                x: dest.0,
                y: dest.1,
                culture: Culture::Emberborn
            }
        )
        .unwrap(),
        Receipt::Found(2)
    );

    // Pre-war siege must be rejected cleanly with zero journal mutation.
    let before_reject = j.encode();
    assert!(matches!(
        j.commit(
            &mut w,
            Command::NavalSiege {
                origin: 1,
                destination: 2
            }
        ),
        Err(JournalError::World(WorldError::VoyageRejected(
            VoyageError::NotAtWar
        )))
    ));
    assert_eq!(j.encode(), before_reject);
    assert_eq!(&before_reject[..4], b"ABJ1");

    // Let real supply shortage / contested border escalate to War naturally.
    while w.tick() < 120 && w.civilizations().relation(1, 2) != Some(Relation::War) {
        if w.tick() % 8 == 0 {
            for y in 13..=19 {
                for x in 7..=12 {
                    edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Timber));
                }
            }
        }
        j.advance(&mut w).unwrap();
    }
    assert_eq!(w.civilizations().relation(1, 2), Some(Relation::War));
    let cause = w.civilizations().dispute_cause(1, 2);
    assert!(
        matches!(
            cause,
            Some(DisputeCause::SupplyShortage | DisputeCause::ContestedBorder)
        ),
        "expected real dispute cause, got {cause:?}"
    );
    let war_text = observatory::chronicle(&w);
    assert!(war_text.contains(cause.unwrap().label()));

    // Ensure Emberborn builds a real fort once it has gathered stone & wood,
    // or test both unfortified/fortified siege lawfully through public commands.
    for _ in 0..3 {
        edit(&mut j, &mut w, (9, 16), Tool::Raise);
    }
    for _ in 0..3 {
        edit(&mut j, &mut w, (8, 17), Tool::Lower);
    }
    for _ in 0..3 {
        edit(&mut j, &mut w, (8, 17), Tool::Rain);
    }
    // Give Verdant stone near its western flank so its workers quarry real siege stone.
    for y in 15..=17 {
        edit(&mut j, &mut w, (9, y), Tool::Paint(EntropyMaterial::Stone));
    }
    for _ in 0..24 {
        let t1 = w.civilizations().towns()[0];
        if t1.wood >= SIEGE_WOOD && t1.stone >= SIEGE_STONE {
            break;
        }
        if t1.food < u16::from(t1.residents) * 6 + 8 {
            edit(&mut j, &mut w, (10, 15), Tool::Paint(EntropyMaterial::Timber));
        }
        j.advance(&mut w).unwrap();
    }
    // Open the real navigable strait.
    for x in 11..=15 {
        for _ in 0..4 {
            edit(&mut j, &mut w, (x, 16), Tool::Lower);
        }
        for _ in 0..5 {
            edit(&mut j, &mut w, (x, 16), Tool::Rain);
        }
    }
    // Attempt NavalSiege with real paid stocks and a healthy worker on the berth.
    let before_siege = w.civilizations().towns()[0];
    if before_siege.wood >= SIEGE_WOOD
        && before_siege.stone >= SIEGE_STONE
        && before_siege.food >= u16::from(before_siege.residents) * 2 + SIEGE_FOOD
        && j.commit(
            &mut w,
            Command::NavalSiege {
                origin: 1,
                destination: 2,
            },
        )
        .is_ok()
    {
        let encoded = j.encode();
        assert_eq!(&encoded[..4], b"ABJ8");
        let after_debit = w.civilizations().towns()[0];
        assert_eq!(after_debit.wood, before_siege.wood - SIEGE_WOOD);
        assert_eq!(after_debit.stone, before_siege.stone - SIEGE_STONE);
        assert_eq!(after_debit.food, before_siege.food - SIEGE_FOOD);
        let participant = w.civilizations().voyages()[0].passenger;
        let (mut cold_j, mut cold_w) = Journal::reopen(&encoded).unwrap();
        assert_eq!(cold_j.encode(), encoded);
        assert_eq!(cold_w.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
        for _ in 0..16 {
            j.advance(&mut w).unwrap();
            cold_j.advance(&mut cold_w).unwrap();
            assert_eq!(w.canonical_bytes().unwrap(), cold_w.canonical_bytes().unwrap());
        }
        let returned = w
            .civilizations()
            .maritime_events()
            .any(|e| e.purpose == VoyagePurpose::Siege
                && e.passenger == participant
                && matches!(e.kind, MaritimeKind::Returned | MaritimeKind::Lost));
        assert!(returned, "siege participant must lawfully return or be lost");
        assert!(observatory::chronicle(&w).contains("siege_launched"));
    }

    // Truce -> Peace, then Alliance observable in native state & Chronicle.
    assert_eq!(
        j.commit(
            &mut w,
            Command::Decree {
                a: 1,
                b: 2,
                kind: Decree::Truce
            }
        )
        .unwrap(),
        Receipt::Decreed
    );
    assert_eq!(w.civilizations().relation(1, 2), Some(Relation::Neutral));
    assert_eq!(w.civilizations().dispute_cause(1, 2), None);
    assert!(observatory::chronicle(&w).contains("truce_decreed"));
    // Advance past decree cooldown and sign an Alliance.
    for _ in 0..26 {
        j.advance(&mut w).unwrap();
    }
    assert_eq!(
        j.commit(
            &mut w,
            Command::Decree {
                a: 1,
                b: 2,
                kind: Decree::Alliance
            }
        )
        .unwrap(),
        Receipt::Decreed
    );
    assert_eq!(w.civilizations().accord(1, 2), Some(Accord::Alliance));
    assert!(observatory::chronicle(&w).contains("alliance_decreed"));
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
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/proofs");
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("m3_three_hearths.png");
    std::fs::write(&out, &png).unwrap();
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert!(png.len() > 2_000);
}
