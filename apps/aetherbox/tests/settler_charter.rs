//! Journal evidence: neither a charter nor its route counts as native citizens.
use aetherbox::{
    civilizations::Culture,
    journal::{Command, Journal, Receipt},
    settlers::ReceiptKind,
    Preset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;

#[test]
fn settlers_several_real_moves_before_native_founding_or_hazard_abort() {
    let (seed, side, preset) = (4507, 32, Preset::BoxWorld);
    let mut world = World::new(seed, preset, side).unwrap();
    let mut log = Journal::new(seed, preset, side).unwrap();
    let (x, y) = (8..24)
        .flat_map(|y| (8..24).map(move |x| (x, y)))
        .find(|&(x, y)| {
            [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
                .into_iter()
                .all(|(nx, ny)| {
                    world.cell(nx, ny).is_some_and(|c| {
                        c.material == EntropyMaterial::Soil
                            && c.water_mu == 0
                            && !c.is_pillar
                            && c.vegetation_mu >= 96
                    })
                })
        })
        .unwrap();
    let Receipt::Settlers(id) = log
        .commit(
            &mut world,
            Command::SendSettlers {
                x,
                y,
                culture: Culture::Dawnfolk,
            },
        )
        .unwrap()
    else {
        panic!("charter not accepted")
    };
    assert!(world.civilizations().towns().is_empty() && world.civilizations().workers().is_empty());
    let sealed = log.encode();
    let (mut cold_log, mut cold) = Journal::reopen(&sealed).unwrap();
    let (mut fork_log, mut scorched) = Journal::reopen(&sealed).unwrap();
    fork_log
        .commit(
            &mut scorched,
            Command::Terrain {
                x,
                y,
                tool: Tool::Lava,
            },
        )
        .unwrap();
    fork_log.advance(&mut scorched).unwrap();
    assert!(scorched.civilizations().towns().is_empty());
    assert!(scorched
        .settler_receipts()
        .any(|(r, city)| r.id == id && r.kind == ReceiptKind::Hazard && city.is_none()));
    let (_, hazard_replay) = Journal::reopen(&fork_log.encode()).unwrap();
    assert_eq!(
        hazard_replay.canonical_bytes().unwrap(),
        scorched.canonical_bytes().unwrap()
    );
    let mut last = (x, y);
    for tick in 1..=16 {
        log.advance(&mut world).unwrap();
        cold_log.advance(&mut cold).unwrap();
        assert_eq!(
            world.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
        if let Some(p) = world.settlers().unwrap().parties().first() {
            let next = p.tile();
            assert_eq!(next.0.abs_diff(last.0) + next.1.abs_diff(last.1), 1);
            assert!(world.civilizations().workers().is_empty());
            last = next;
        } else {
            assert!(tick >= 4);
            break;
        }
    }
    assert_eq!(world.civilizations().towns().len(), 1);
    assert!(world
        .settler_receipts()
        .any(|(r, city)| r.id == id && r.kind == ReceiptKind::Registered && *city == Some(1)));
    assert!(aetherbox::observatory::chronicle(&world).contains("charter_registered"));
}
