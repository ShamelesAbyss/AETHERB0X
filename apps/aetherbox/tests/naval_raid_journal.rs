//! No privileged fixture editing: the authored harbor, famine, supplies,
//! launches, ceasefire, and both continuations use public journal commands.
use aetherbox::{
    civilizations::{Culture, Decree, MaritimeKind, Relation, VoyageError, VoyagePurpose},
    journal::{Command, Journal, JournalError, Receipt},
    observatory::{chronicle, Observatory},
    Preset, Tool, World, WorldError,
};
use eidolith::entropy::EntropyMaterial;

const SEED: u64 = 3;
const SIDE: u16 = 32;
const HOME: (u16, u16) = (10, 16);
const LANDING: (u16, u16) = (16, 16);
const RAID: Command = Command::Raid {
    origin: 1,
    destination: 2,
};

fn edit(j: &mut Journal, w: &mut World, (x, y): (u16, u16), tool: Tool) {
    assert_eq!(
        j.commit(w, Command::Terrain { x, y, tool }).unwrap(),
        Receipt::Terrain
    );
}

fn replant(j: &mut Journal, w: &mut World) {
    for y in 13..=19 {
        for x in 7..=12 {
            edit(j, w, (x, y), Tool::Paint(EntropyMaterial::Timber));
        }
    }
}

fn initial() -> (Journal, World) {
    let mut j = Journal::new(SEED, Preset::BoxWorld, SIDE).unwrap();
    let mut w = World::new(SEED, Preset::BoxWorld, SIDE).unwrap();
    for (x, y) in [HOME, LANDING] {
        for _ in 0..3 {
            edit(&mut j, &mut w, (x, y), Tool::Raise);
        }
    }
    // Strip forage in the receiving town's real work radius. Its actual
    // food runs out to create border war, no injected Relation::War.
    for y in 13..=19 {
        for x in 13..=19 {
            edit(&mut j, &mut w, (x, y), Tool::Paint(EntropyMaterial::Stone));
        }
    }
    replant(&mut j, &mut w);
    assert_eq!(
        j.commit(
            &mut w,
            Command::Found {
                x: HOME.0,
                y: HOME.1,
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
                x: LANDING.0,
                y: LANDING.1,
                culture: Culture::Emberborn
            }
        )
        .unwrap(),
        Receipt::Found(2)
    );
    let at_peace = j.encode();
    assert!(matches!(
        j.commit(&mut w, RAID),
        Err(JournalError::World(WorldError::VoyageRejected(
            VoyageError::NotAtWar
        )))
    ));
    assert_eq!(j.encode(), at_peace);
    // Public forestry replants the small island before the next work cycle;
    // every harvested supply and famine tick still comes from the sim.
    while w.tick() < 88 && w.civilizations().relation(1, 2) != Some(Relation::War) {
        if w.tick() % 8 == 0 {
            replant(&mut j, &mut w);
        }
        j.advance(&mut w).unwrap();
    }
    assert_eq!(
        w.civilizations().relation(1, 2),
        Some(Relation::War),
        "hostile scenario needs real border famine, towns: {:?}",
        w.civilizations().towns()
    );
    // A real nearby flood prompts an existing worker to walk to the dry
    // home dock. No fixture-specific worker placement or authority bypass.
    for _ in 0..3 {
        edit(&mut j, &mut w, (9, 16), Tool::Raise);
    }
    for _ in 0..3 {
        edit(&mut j, &mut w, (8, 17), Tool::Lower);
    }
    for _ in 0..3 {
        edit(&mut j, &mut w, (8, 17), Tool::Rain);
    }
    for _ in 0..2 {
        j.advance(&mut w).unwrap();
    }
    assert!(
        w.civilizations()
            .workers()
            .iter()
            .any(|a| a.town == 1 && (a.x, a.y) == HOME && a.hp >= 70),
        "shelter route did not reach dock: {:?}",
        w.civilizations().workers()
    );
    // Carve and fill the sea only after the two towns have done real work.
    // Tidal flooding would otherwise keep nearby workers in CORTEX shelter.
    for x in 11..=15 {
        for _ in 0..4 {
            edit(&mut j, &mut w, (x, 16), Tool::Lower);
        }
        for _ in 0..5 {
            edit(&mut j, &mut w, (x, 16), Tool::Rain);
        }
    }
    (j, w)
}

#[test]
fn journal_cold_fork_proves_raid_landing_vs_ceasefire_return() {
    let (mut journal, mut warm) = initial();
    assert_eq!(
        journal.commit(&mut warm, RAID).unwrap_or_else(|e| panic!(
            "failed to launch paid raid: {e:?}, towns: {:?}",
            warm.civilizations().towns()
        )),
        Receipt::Voyage
    );
    let id = warm.civilizations().voyages()[0].passenger;
    for _ in 0..2 {
        journal.advance(&mut warm).unwrap();
    }
    assert_eq!(warm.civilizations().voyages()[0].position, (12, 16));

    // Real, publicly paid crossing: the previous and current observations
    // lie on wetted cells authored by ordinary tools, with no private edits.
    let pane = [768, 768];
    let camera = aetherbox::view::Camera::fit(SIDE, pane);
    let exact = warm.canonical_bytes().unwrap();
    let mut foam = Vec::new();
    assert_eq!(warm.previous_boat_tile(id), Some((11, 16)));
    let wake = aetherbox::voyage_wakes::append(&warm, camera, pane, 1.0, &mut foam);
    assert_eq!(wake.boats, 1);
    assert!((2..=8).contains(&wake.quads));
    assert_eq!(warm.canonical_bytes().unwrap(), exact);
    assert!(foam.iter().all(|q| q.x0 >= 11.0 * 24.0
        && q.x1 <= 13.0 * 24.0
        && q.y0 >= 16.0 * 24.0
        && q.y1 <= 17.0 * 24.0));

    let fork = journal.encode();
    let (mut cold_j, mut cold) = Journal::reopen(&fork).unwrap();
    let (mut truce_j, mut truce) = Journal::reopen(&fork).unwrap();
    assert_eq!(
        warm.canonical_bytes().unwrap(),
        cold.canonical_bytes().unwrap()
    );
    assert_eq!(
        cold.canonical_bytes().unwrap(),
        truce.canonical_bytes().unwrap()
    );
    assert_eq!(
        truce_j
            .commit(
                &mut truce,
                Command::Decree {
                    a: 1,
                    b: 2,
                    kind: Decree::Truce
                }
            )
            .unwrap(),
        Receipt::Decreed
    );
    assert_eq!(truce.civilizations().voyages()[0].position, (12, 16));
    let mut observer = Observatory::new();
    let mut cold_observer = Observatory::new();
    let mut truce_observer = Observatory::new();
    for _ in 0..4 {
        journal.advance(&mut warm).unwrap();
        cold_j.advance(&mut cold).unwrap();
        truce_j.advance(&mut truce).unwrap();
        observer.record(&warm, None);
        cold_observer.record(&cold, None);
        truce_observer.record(&truce, None);
        assert_eq!(
            warm.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
    }
    assert_eq!(journal.encode(), cold_j.encode());
    assert!(warm.civilizations().voyages().is_empty());
    assert!(truce.civilizations().voyages().is_empty());
    foam.clear();
    assert_eq!(
        aetherbox::voyage_wakes::append(&warm, camera, pane, 1.0, &mut foam).boats,
        0
    );
    assert!(foam.is_empty());
    let warm_worker = warm
        .civilizations()
        .workers()
        .iter()
        .find(|w| w.id == id)
        .unwrap();
    let truce_worker = truce
        .civilizations()
        .workers()
        .iter()
        .find(|w| w.id == id)
        .unwrap();
    assert_eq!(
        (warm_worker.town, warm_worker.x, warm_worker.y),
        (1, LANDING.0, LANDING.1)
    );
    assert_eq!(truce_worker.town, 1);
    assert!(truce_worker.x <= HOME.0);
    assert!(warm
        .civilizations()
        .maritime_events()
        .any(|e| e.kind == MaritimeKind::Arrived
            && e.purpose == VoyagePurpose::Raid
            && e.passenger == id));
    assert!(truce
        .civilizations()
        .maritime_events()
        .any(|e| e.kind == MaritimeKind::Returned
            && e.purpose == VoyagePurpose::Raid
            && e.passenger == id));
    assert!(!truce
        .civilizations()
        .maritime_events()
        .any(|e| e.kind == MaritimeKind::Arrived));
    let raid_json = observer.json(&warm, 65_536).unwrap();
    let truce_json = truce_observer.json(&truce, 65_536).unwrap();
    assert_eq!(raid_json, cold_observer.json(&cold, 65_536).unwrap());
    assert!(raid_json.contains("\"source\":\"maritime\",\"kind\":\"raid_arrived\""));
    assert!(truce_json.contains("\"source\":\"maritime\",\"kind\":\"raid_returned\""));
    assert!(!truce_json.contains("\"kind\":\"raid_arrived\""));
    assert!(chronicle(&warm).contains("maritime | raid_arrived"));
    assert!(chronicle(&truce).contains("maritime | raid_returned"));
    assert!(raid_json.contains("\"gpu_timestamp_us\":{\"status\":\"UNMEASURED\",\"value\":null}"));

    let (end_j, end_w) = Journal::reopen(&truce_j.encode()).unwrap();
    assert_eq!(end_j.encode(), truce_j.encode());
    assert_eq!(
        end_w.canonical_bytes().unwrap(),
        truce.canonical_bytes().unwrap()
    );
}

#[test]
fn allied_food_crosses_actual_sea_once_and_replays_with_same_crew() {
    let (mut j, mut warm) = initial();
    j.commit(
        &mut warm,
        Command::Decree {
            a: 1,
            b: 2,
            kind: Decree::Alliance,
        },
    )
    .unwrap();
    let before = warm.civilizations().towns()[0].food;
    assert_eq!(
        j.commit(
            &mut warm,
            Command::Supply {
                origin: 1,
                destination: 2
            }
        )
        .unwrap_or_else(|e| panic!("source stocks {:?}: {e:?}", warm.civilizations().towns())),
        Receipt::Voyage
    );
    assert_eq!(warm.civilizations().towns()[0].food, before - 16);
    let voyage = &warm.civilizations().voyages()[0];
    let crew = voyage.passenger;
    assert_eq!(voyage.cargo_food, 12);
    let (mut clone_j, mut cold) = Journal::reopen(&j.encode()).unwrap();
    for _ in 0..14 {
        j.advance(&mut warm).unwrap();
        clone_j.advance(&mut cold).unwrap();
        assert_eq!(
            warm.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
    }
    let mut events = warm
        .civilizations()
        .maritime_events()
        .filter(|e| e.passenger == crew && e.purpose == VoyagePurpose::Supply);
    assert!(events.any(|e| e.kind == MaritimeKind::Delivered && e.cargo_food == 12));
    assert!(events.any(|e| e.kind == MaritimeKind::Returned));
    assert!(warm
        .civilizations()
        .workers()
        .iter()
        .any(|w| w.id == crew && w.town == 1));
    assert!(chronicle(&warm).contains("supply_delivered"));
}
