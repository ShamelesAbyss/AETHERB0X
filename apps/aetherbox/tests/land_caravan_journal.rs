//! Public portable journal exercises the actual native caravan authority.
use aetherbox::{
    civilizations::{CaravanEventKind, Culture, Decree},
    journal::{Command, Journal, Receipt},
    Preset, World,
};

#[test]
fn real_land_caravan_reopens_mid_trip_and_finishes_with_same_crew_and_cargo() {
    let seed = 4507;
    let mut world = World::new(seed, Preset::BoxWorld, 64).unwrap();
    let mut journal = Journal::new(seed, Preset::BoxWorld, 64).unwrap();
    let mut ids = vec![];
    for x in [27, 35] {
        if let Receipt::Found(id) = journal
            .commit(
                &mut world,
                Command::Found {
                    x,
                    y: 30,
                    culture: Culture::Dawnfolk,
                },
            )
            .unwrap()
        {
            ids.push(id);
        } else {
            panic!("expected an actual civic founder");
        }
    }
    let [origin, destination]: [u32; 2] = ids.try_into().unwrap();
    let launch = Command::LandCaravan {
        origin,
        destination,
    };
    let before = journal.encode();
    assert!(journal.commit(&mut world, launch).is_err());
    assert_eq!(journal.encode(), before);
    journal
        .commit(
            &mut world,
            Command::Decree {
                a: origin,
                b: destination,
                kind: Decree::Alliance,
            },
        )
        .unwrap();
    let id = match journal.commit(&mut world, launch).unwrap() {
        Receipt::LandCaravan(id) => id,
        other => panic!("expected a paid caravan, not {other:?}"),
    };
    let crew = world.civilizations().caravans()[0].crew;
    let path = world.civilizations().caravans()[0].route().to_vec();
    assert!(
        world.road_trails().is_none(),
        "a planned route cannot draw a road"
    );
    for _ in 0..3 {
        journal.advance(&mut world).unwrap();
    }
    assert!(world
        .civilizations()
        .caravans()
        .iter()
        .any(|c| c.id == id && c.crew == crew));
    let initial_trails: Vec<_> = world.road_trails().unwrap().edges().collect();
    assert_eq!(initial_trails.len(), 3);
    assert!(initial_trails.iter().all(|edge| edge.passes == 1));
    assert!(!initial_trails
        .iter()
        .any(|edge| edge.to == *path.last().unwrap()));
    let original = journal.encode();
    let (mut recovered, mut cold) = Journal::reopen(&original).unwrap();
    assert_eq!(recovered.encode(), original);
    assert_eq!(
        cold.civilizations().caravans(),
        world.civilizations().caravans()
    );
    assert_eq!(
        cold.canonical_bytes().unwrap(),
        world.canonical_bytes().unwrap()
    );
    for _ in 0..28 {
        journal.advance(&mut world).unwrap();
        recovered.advance(&mut cold).unwrap();
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
    }
    let roads: Vec<_> = cold.road_trails().unwrap().edges().collect();
    assert_eq!(roads.len(), path.len() - 1);
    assert!(roads.iter().all(|edge| edge.passes == 2));
    assert!(roads
        .iter()
        .any(|edge| edge.from == path[0] && edge.last_tick > 8));
    let events: Vec<_> = cold
        .civilizations()
        .caravan_events()
        .filter(|e| e.id == id)
        .copied()
        .collect();
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind == CaravanEventKind::Exchanged && e.crew == crew && e.units == 2)
            .count(),
        1
    );
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind == CaravanEventKind::Returned && e.crew == crew && e.units == 2)
            .count(),
        1
    );
    let after = recovered.encode();
    assert!(recovered
        .commit(&mut cold, Command::CancelLandCaravan(id))
        .is_err());
    assert_eq!(recovered.encode(), after);
}
