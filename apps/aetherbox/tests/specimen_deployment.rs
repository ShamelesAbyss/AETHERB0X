use aetherbox::{
    bestiary::{BestiaryError, BiomeProfile, Kind},
    journal::{Command, Journal, JournalError, Receipt},
    specimen_studio::{author, CatalogEntry},
    Preset, World,
};
use eidolith_ethelia::{
    blueprint::DevelopmentalStage,
    taxonomy::{BodyPlan, KingdomId},
};

#[test]
fn deployed_specimen_keeps_exact_card_and_reserves_real_habitat_across_replay() {
    let (seed, side, preset) = (4507, 32, Preset::BoxWorld);
    let entry = CatalogEntry {
        kingdom: KingdomId::VerdantWoodlands,
        plan: BodyPlan::HexapodArthropod,
    };
    let stage = DevelopmentalStage::MatureAdult;
    let design = 29;
    let mut world = World::new(seed, preset, side).unwrap();
    let mut journal = Journal::new(seed, preset, side).unwrap();
    let (x, y) = (1..side - 1)
        .flat_map(|y| (1..side - 1).map(move |x| (x, y)))
        .find(|&(x, y)| {
            world
                .cell(x, y)
                .is_some_and(|c| BiomeProfile::TemperateCanopy.admits(c))
        })
        .unwrap();
    let command = Command::DeploySpecimen {
        x,
        y,
        entry,
        stage,
        design,
    };
    let Receipt::SpecimenDeployed(id) = journal.commit(&mut world, command).unwrap() else {
        panic!("missing real specimen")
    };
    let card = author(seed, design, entry, stage)
        .unwrap()
        .card
        .export_eth1();
    assert_eq!(world.field().unwrap().get(id).unwrap().card(), &card);
    let before = journal.encode();
    assert!(matches!(
        journal.commit(
            &mut world,
            Command::Spawn {
                x,
                y,
                kind: Kind::VerdantStag
            }
        ),
        Err(JournalError::Bestiary(BestiaryError::Occupied))
    ));
    assert_eq!(before, journal.encode());
    let (mut copy, mut cold) = Journal::reopen(&before).unwrap();
    for _ in 0..10 {
        assert_eq!(
            cold.canonical_bytes().unwrap(),
            world.canonical_bytes().unwrap()
        );
        journal.advance(&mut world).unwrap();
        copy.advance(&mut cold).unwrap();
    }
    let actor = world.field().unwrap().get(id).unwrap();
    assert_eq!(actor.id(), id);
    assert_eq!(actor.card(), &card);
    assert_eq!(actor.age_ticks(), 10);
    assert_eq!(
        cold.canonical_bytes().unwrap(),
        world.canonical_bytes().unwrap()
    );
}
