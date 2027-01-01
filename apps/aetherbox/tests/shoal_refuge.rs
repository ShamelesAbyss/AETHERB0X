// SPDX-License-Identifier: Apache-2.0
//! A real Shattered Seas shoal patch, isolated from the Android atlas census.
use aetherbox::{
    bestiary::Kind::AbyssShoal,
    journal::{Command, Journal, Receipt},
    powers::{Direction, Power},
    Preset, World,
};

fn tap(world: &mut World, journal: &mut Journal, power: Power) {
    let command = Command::Power {
        x: 16,
        y: 34,
        power,
        direction: Direction::East,
        brush: None,
    };
    assert!(matches!(
        journal.commit(world, command).unwrap(),
        Receipt::Power(r) if r.changed > 0
    ));
}

fn replay(journal: &Journal, world: &World) -> (Journal, World) {
    let bytes = journal.encode();
    let (saved, restored) = Journal::reopen(&bytes).unwrap();
    assert_eq!(saved.encode(), bytes);
    assert_eq!(restored.tick(), world.tick());
    assert!(restored.canonical_bytes().unwrap() == world.canonical_bytes().unwrap());
    (saved, restored)
}

#[test]
fn timely_rain_prevents_a_shoal_loss_after_dryspell() {
    let base = Journal::new_dominion(9181, Preset::ShatteredSeas, 64, false, true).unwrap();
    let (mut base, mut sea) = Journal::reopen(&base.encode()).unwrap();
    // The inhabited atlas puts a shoal group on these three tiles. Recreate only
    // that group using normal commands, keeping the generated coast intact.
    let ids = [(16, 34), (17, 34), (16, 33)].map(|(x, y)| {
        let spawn = Command::Spawn {
            x,
            y,
            kind: AbyssShoal,
        };
        match base.commit(&mut sea, spawn).unwrap() {
            Receipt::Spawn(id) => id,
            other => panic!("unexpected spawn receipt {other:?}"),
        }
    });

    let (mut drought, mut dry) = replay(&base, &sea);
    tap(&mut dry, &mut drought, Power::Dryspell);
    assert!(AbyssShoal.suitable(sea.cell(16, 34).unwrap()));
    assert_eq!(dry.cell(16, 34).unwrap().water_mu, 0);
    let before = dry.canonical_bytes().unwrap();
    let original = sea.habitat_signs(ids[0]).unwrap();
    let stranded = dry.habitat_signs(ids[0]).unwrap();
    assert!(!original.exposed && stranded.exposed && !stranded.can_feed_here);
    assert!(original.open_exits >= 2);
    assert_eq!(stranded.refuge, None);
    assert_eq!(stranded.open_exits, 0);
    assert!(dry.canonical_bytes().unwrap() == before);
    assert_eq!(
        stranded,
        replay(&drought, &dry).1.habitat_signs(ids[0]).unwrap()
    );
    for _ in 0..4 {
        base.advance(&mut sea).unwrap();
        drought.advance(&mut dry).unwrap();
    }
    for id in ids {
        assert!(dry.bestiary().get(id).unwrap().health < sea.bestiary().get(id).unwrap().health);
    }

    // Fork the saved drought while the animals are still alive.
    let (mut rain, mut refilled) = replay(&drought, &dry);
    tap(&mut refilled, &mut rain, Power::RainHalo);
    assert!(AbyssShoal.suitable(refilled.cell(16, 34).unwrap()));
    assert!(!refilled.habitat_signs(ids[0]).unwrap().exposed);
    for _ in dry.tick()..12 {
        base.advance(&mut sea).unwrap();
        drought.advance(&mut dry).unwrap();
        rain.advance(&mut refilled).unwrap();
    }
    for survivors in [&sea, &refilled] {
        assert_eq!(survivors.bestiary().losses(AbyssShoal), 0);
        assert!(ids.iter().all(|&id| survivors.bestiary().get(id).is_some()));
    }
    assert_eq!(dry.bestiary().losses(AbyssShoal), 1);
    assert!(dry.bestiary().get(ids[1]).is_none());
    let escaped = dry.bestiary().get(ids[0]).unwrap();
    assert_ne!((escaped.x, escaped.y), (16, 34));
    assert!(escaped.health < refilled.bestiary().get(ids[0]).unwrap().health);

    for (journal, world) in [(&base, &sea), (&drought, &dry), (&rain, &refilled)] {
        assert_eq!(world.tick(), 12);
        replay(journal, world);
    }
}
