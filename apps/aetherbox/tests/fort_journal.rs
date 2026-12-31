//! Public gameplay proof: the scenario paints resource-bearing terrain, while
//! native residents choose and perform actual work; no stocks are seeded.
use aetherbox::{
    civilizations::{Culture, FortError, Job, FORT_STONE_COST, FORT_WOOD_COST},
    journal::{Command, Journal, JournalError, Receipt},
    Preset, Tool, World, WorldError,
};
use eidolith::entropy::EntropyMaterial;

const SIDE: u16 = 32;
const SEED: u64 = 2;
const HOME: (u16, u16) = (10, 16);
const BUILD: Command = Command::Fortify(1);

fn terrain(j: &mut Journal, w: &mut World, (x, y): (u16, u16), tool: Tool) {
    assert_eq!(
        j.commit(w, Command::Terrain { x, y, tool }).unwrap(),
        Receipt::Terrain
    );
}

fn resource_patch(j: &mut Journal, w: &mut World, material: EntropyMaterial) {
    for y in 13u16..=19 {
        for x in 7u16..=13 {
            if x.abs_diff(HOME.0) + y.abs_diff(HOME.1) <= 3 {
                terrain(j, w, (x, y), Tool::Paint(material));
            }
        }
    }
}

#[test]
fn paid_fort_records_real_work_then_replays_without_a_second_debit() {
    let mut w = World::new(SEED, Preset::BoxWorld, SIDE).unwrap();
    let mut j = Journal::new(SEED, Preset::BoxWorld, SIDE).unwrap();
    for _ in 0..3 {
        terrain(&mut j, &mut w, HOME, Tool::Raise);
    }
    resource_patch(&mut j, &mut w, EntropyMaterial::Timber);
    assert_eq!(
        j.commit(
            &mut w,
            Command::Found {
                culture: Culture::Stonekin,
                x: HOME.0,
                y: HOME.1,
            }
        )
        .unwrap(),
        Receipt::Found(1)
    );
    let initial = j.encode();
    assert!(matches!(
        j.commit(&mut w, BUILD),
        Err(JournalError::World(WorldError::FortRejected(
            FortError::InsufficientSupplies
        )))
    ));
    assert_eq!(j.encode(), initial);

    let mut current = EntropyMaterial::Timber;
    let mut built = false;
    let (mut felled, mut quarried) = (false, false);
    for _ in 0..48 {
        let t = w.civilizations().towns()[0];
        if t.wood >= FORT_WOOD_COST && t.stone >= FORT_STONE_COST {
            match j.commit(&mut w, BUILD) {
                Ok(receipt) => {
                    assert_eq!(receipt, Receipt::Fortified);
                    let after = w.civilizations().towns()[0];
                    assert_eq!(after.id, t.id);
                    assert_eq!(after.food, t.food);
                    assert_eq!(after.wood + FORT_WOOD_COST, t.wood);
                    assert_eq!(after.stone + FORT_STONE_COST, t.stone);
                    built = true;
                    break;
                }
                Err(JournalError::World(WorldError::FortRejected(FortError::EmptyTown))) => {}
                other => panic!("unexpected attempt: {other:?}"),
            }
        }
        // Authored forestry/quarry assistance, not direct stock edits. Keep
        // a short quarry shift bounded by the town's real food reserve.
        let desired = if t.wood < FORT_WOOD_COST || t.food < u16::from(t.residents) * 6 + 8 {
            EntropyMaterial::Timber
        } else {
            EntropyMaterial::Stone
        };
        if desired != current || (desired == EntropyMaterial::Timber && w.tick() % 2 == 0) {
            current = desired;
            resource_patch(&mut j, &mut w, current);
        }
        j.advance(&mut w).unwrap();
        felled |= w
            .civilizations()
            .workers()
            .iter()
            .any(|worker| worker.job == Job::Fell);
        quarried |= w
            .civilizations()
            .workers()
            .iter()
            .any(|worker| worker.job == Job::Quarry);
    }
    assert!(
        built && felled && quarried,
        "public forestry/quarry scenario did not fund the fort: {:?}",
        w.civilizations().towns()
    );
    assert!(w.civilizations().is_fortified(1));
    let bytes = j.encode();
    let world = w.canonical_bytes().unwrap();
    assert!(matches!(
        j.commit(&mut w, BUILD),
        Err(JournalError::World(WorldError::FortRejected(
            FortError::AlreadyFortified
        )))
    ));
    assert_eq!(j.encode(), bytes);
    assert_eq!(w.canonical_bytes().unwrap(), world);
    let (cold_log, cold) = Journal::reopen(&bytes).unwrap();
    assert_eq!(cold_log.encode(), bytes);
    assert_eq!(cold.canonical_bytes().unwrap(), world);
    assert!(cold.civilizations().is_fortified(1));
    assert_eq!(cold.civilizations().towns()[0].id, 1);
}
