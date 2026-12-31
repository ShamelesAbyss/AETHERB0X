//! Real paid construction and a selected caravan route, using public ABJ only.
use aetherbox::{
    civilizations::{Culture, Decree},
    footbridges::{BridgeAxis, BridgeSpec},
    journal::{Command, Journal, Receipt},
    powers::{Direction, Intensity},
    tide_call::TideSpec,
    Preset, Tool, World,
};

#[test]
fn paid_bridge_keeps_water_and_explicit_caravan_reopens_the_same_crossing() {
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
    assert_eq!(j.encode(), r.encode());
}
