//! Real paid construction through the public journal and private host cache.
use aetherbox::{
    checkpoint_sections::{decode_sections, encode_sections, Binding, SectionTag},
    civilizations::{Culture, Decree},
    footbridges::{BridgeAxis, BridgeSpec},
    journal::{Command, Journal, Receipt},
    local_checkpoint_payload::{capture_local_payload, reopen_local_payload, LocalPayloadError},
    powers::{Direction, Intensity},
    staged_world_install::{reopen_world, InstallError},
    tide_call::TideSpec,
    Preset, Tool, World,
};

fn paid_bridge() -> (World, Journal, BridgeSpec) {
    let mut w = World::new(4507, Preset::BoxWorld, 64).unwrap();
    let mut j = Journal::new(4507, Preset::BoxWorld, 64).unwrap();
    for (x, id) in [(27, 1), (35, 2)] {
        assert_eq!(
            j.commit(
                &mut w,
                Command::Found {
                    x,
                    y: 30,
                    culture: Culture::Dawnfolk
                }
            )
            .unwrap(),
            Receipt::Found(id)
        );
    }
    j.commit(
        &mut w,
        Command::Decree {
            a: 1,
            b: 2,
            kind: Decree::Alliance,
        },
    )
    .unwrap();
    let spec = BridgeSpec {
        town: 1,
        wet: (28, 30),
        axis: BridgeAxis::EastWest,
    };
    assert_eq!(w.footbridge_sponsor(spec.wet, spec.axis), Some(1));
    let before = j.encode();
    assert!(j.commit(&mut w, Command::BuildFootbridge(spec)).is_err());
    assert_eq!(j.encode(), before);
    assert!(w.footbridges().is_none());
    j.commit(
        &mut w,
        Command::Terrain {
            x: 28,
            y: 29,
            tool: Tool::Rain,
        },
    )
    .unwrap();
    j.commit(
        &mut w,
        Command::Tide(TideSpec {
            x: 28,
            y: 29,
            direction: Direction::South,
            half_width: 0,
            reach: 1,
            intensity: Intensity::Gentle,
        }),
    )
    .unwrap();
    let water = w.cell(28, 30).unwrap();
    assert_eq!(water.water_mu, 120);
    let stores = w.civilizations().towns()[0].wood;
    assert_eq!(
        j.commit(&mut w, Command::BuildFootbridge(spec)).unwrap(),
        Receipt::FootbridgeBuilt(1)
    );
    assert_eq!(w.cell(28, 30), Some(water));
    assert_eq!(
        w.civilizations().towns()[0].wood,
        stores - aetherbox::FOOTBRIDGE_WOOD
    );
    let original = j.encode();
    assert!(j.commit(&mut w, Command::BuildFootbridge(spec)).is_err());
    assert_eq!(j.encode(), original);
    (w, j, spec)
}

#[test]
fn paid_bridge_keeps_water_and_explicit_caravan_reopens_the_same_crossing() {
    let (mut w, mut j, spec) = paid_bridge();
    let original = j.encode();
    let (mut old_j, mut old) = Journal::reopen(&original).unwrap();
    assert_eq!(old.canonical_bytes().unwrap(), w.canonical_bytes().unwrap());
    if old_j
        .commit(
            &mut old,
            Command::LandCaravan {
                origin: 1,
                destination: 2,
            },
        )
        .is_ok()
    {
        assert!(!old.civilizations().caravans()[0]
            .route()
            .contains(&spec.wet));
    }
    assert_eq!(
        j.commit(
            &mut w,
            Command::BridgeCaravan {
                origin: 1,
                destination: 2,
                bridge: 1
            }
        )
        .unwrap(),
        Receipt::LandCaravan(1)
    );
    assert!(
        capture_local_payload(&w, &j).is_err(),
        "away crew is replay only"
    );
    let voyage = &w.civilizations().caravans()[0];
    assert_eq!(&voyage.route()[0..3], &[(27, 30), (28, 30), (29, 30)]);
    let crew = voyage.crew;
    let (mut r, mut cold) = Journal::reopen(&j.encode()).unwrap();
    assert_eq!(cold.civilizations().caravans()[0].crew, crew);
    assert_eq!(
        w.canonical_bytes().unwrap(),
        cold.canonical_bytes().unwrap()
    );
    let mut reached_wet = false;
    let mut reached_east_bank = false;
    for _ in 0..16 {
        j.advance(&mut w).unwrap();
        if let Some(crew) = w.civilizations().caravans().first() {
            if crew.position == spec.wet && w.cell(28, 30).unwrap().water_mu > 32 {
                reached_wet = true;
            }
            if reached_wet && crew.position == (29, 30) {
                reached_east_bank = true;
            }
        }
        r.advance(&mut cold).unwrap();
        assert_eq!(
            w.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
    }
    assert!(
        reached_wet && reached_east_bank,
        "the existing crew must physically cross both sides"
    );
    for _ in 0..32 {
        if w.civilizations().caravans().is_empty() {
            break;
        }
        j.advance(&mut w).unwrap();
        r.advance(&mut cold).unwrap();
    }
    assert!(w.civilizations().caravans().is_empty());
    assert!(w.civilizations().has_caravan_history());
    assert!(w.road_trails().is_some());
    assert!(
        capture_local_payload(&w, &j).is_err(),
        "terminal caravan history is replay only"
    );
    assert_eq!(
        w.canonical_bytes().unwrap(),
        cold.canonical_bytes().unwrap()
    );
    assert_eq!(j.encode(), r.encode());
}

#[test]
fn paid_bridge_cache_preserves_a_closed_deck_and_matches_its_exact_build() {
    let (mut w, mut j, spec) = paid_bridge();
    let deck = w.footbridges().unwrap().bridges()[0];
    let paid_stock = w.civilizations().towns()[0].wood;
    assert!(w.bridge_live(deck));
    j.commit(
        &mut w,
        Command::Terrain {
            x: spec.wet.0,
            y: spec.wet.1,
            tool: Tool::Rain,
        },
    )
    .unwrap();
    assert!(!w.bridge_live(deck));
    let abj = j.encode();
    let acp = capture_local_payload(&w, &j).unwrap();
    let (_, mut restored) = reopen_local_payload(&abj, &acp, |a, b| a == abj && b == acp).unwrap();
    let (mut replay, mut cold) = Journal::reopen(&abj).unwrap();
    assert_eq!(
        restored.canonical_bytes().unwrap(),
        cold.canonical_bytes().unwrap()
    );
    assert_eq!(restored.civilizations().towns()[0].wood, paid_stock);
    assert_eq!(restored.footbridges().unwrap().bridges(), &[deck]);
    assert!(!restored.bridge_live(deck));
    for _ in 0..4 {
        restored.advance().unwrap();
        replay.advance(&mut cold).unwrap();
        assert_eq!(
            restored.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
    }

    // This fixture has no workshop witness; ACP1's 12-byte prefix is followed
    // by its ACS envelope. Recompute structural framing for negative tests so
    // a malformed bridge, not simply a mismatched envelope CRC, gets rejected.
    assert_eq!(&acp[8..12], &[0; 4]);
    let binding = Binding {
        side: w.side(),
        seed: w.seed(),
        tick: w.tick(),
    };
    let envelope = &acp[12..];
    let view = decode_sections(envelope, binding).unwrap();
    assert!(matches!(
        reopen_world(envelope, binding, Preset::BoxWorld, None),
        Err(InstallError::FootbridgeBinding)
    ));
    let section = view.get(SectionTag::Footbridge).unwrap();
    let mut forged = section.to_vec();
    forged[16] += 1; // valid unrelated location, same sponsor and ID
    let mut bad_sponsor = section.to_vec();
    bad_sponsor[12] = 3; // no such retained town
    let mut extra = section.to_vec();
    extra[6] = 2; // append structurally valid second bridge with no build command
    extra.extend(2u32.to_le_bytes());
    extra.extend(1u32.to_le_bytes());
    extra.extend(20u16.to_le_bytes());
    extra.extend(20u16.to_le_bytes());
    extra.push(0);
    for alternative in [
        None,
        Some(forged.as_slice()),
        Some(bad_sponsor.as_slice()),
        Some(extra.as_slice()),
    ] {
        let pieces: Vec<_> = view
            .iter()
            .filter_map(|(tag, bytes)| {
                if tag == SectionTag::Footbridge {
                    alternative.map(|bytes| (tag, bytes))
                } else {
                    Some((tag, bytes))
                }
            })
            .collect();
        let envelope = encode_sections(binding, &pieces).unwrap();
        let mut wrong = acp[..12].to_vec();
        wrong[4..8].copy_from_slice(&(envelope.len() as u32).to_le_bytes());
        wrong.extend(envelope);
        assert!(matches!(
            reopen_local_payload(&abj, &wrong, |_, _| true),
            Err(LocalPayloadError::Resume(_))
        ));
    }
    let (_, fallback) = Journal::reopen(&abj).unwrap();
    assert_eq!(
        fallback.canonical_bytes().unwrap(),
        w.canonical_bytes().unwrap()
    );
    assert_eq!(capture_local_payload(&w, &j).unwrap(), acp);
}
