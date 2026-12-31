//! Public-only qualification through actual native erosion. The headwater
//! is raised in-game; no private terrain fields or synthetic sediment are used.
use aetherbox::{
    journal::{Command, Journal, JournalError, Receipt},
    powers::Intensity,
    siltweave::{SiltweaveError, SiltweaveReceipt, SiltweaveSpec},
    Preset, Tool, World,
};

#[test]
fn public_rain_erosion_then_siltweave_reopens_and_preserves_native_mass() {
    const DONOR: (u16, u16) = (3, 21);
    const BANK: (u16, u16) = (4, 21);
    let mut world = World::new(4507, Preset::BoxWorld, 32).unwrap();
    let mut journal = Journal::new(4507, Preset::BoxWorld, 32).unwrap();
    let spec = SiltweaveSpec {
        x: DONOR.0,
        y: DONOR.1,
        radius: 1,
        intensity: Intensity::Steady,
    };
    let dry_journal = journal.encode();
    let dry_state = world.canonical_bytes().unwrap();
    assert!(matches!(
        journal.commit(&mut world, Command::Siltweave(spec)),
        Err(JournalError::Siltweave(SiltweaveError::NoTransfer))
    ));
    assert_eq!(journal.encode(), dry_journal);
    assert_eq!(world.canonical_bytes().unwrap(), dry_state);
    for tool in [Tool::Raise, Tool::Rain] {
        assert_eq!(
            journal
                .commit(&mut world, Command::Terrain { x: 2, y: 21, tool })
                .unwrap(),
            Receipt::Terrain,
        );
    }
    journal.advance(&mut world).unwrap();
    let legacy = journal.encode();
    let before = |x, y| world.cell(x, y).unwrap();
    assert_eq!(before(DONOR.0, DONOR.1).water_mu, 36);
    assert_eq!(before(DONOR.0, DONOR.1).sediment_suspended_mu, 2);
    assert_eq!(before(BANK.0, BANK.1).water_mu, 0);
    let tiles: Vec<_> = (0..32).flat_map(|y| (0..32).map(move |x| (x, y))).collect();
    let expected = tiles
        .iter()
        .map(|&(x, y)| {
            let mut c = before(x, y);
            if (x, y) == DONOR {
                c.sediment_suspended_mu -= 2;
            } else if (x, y) == BANK {
                c.deposited_sediment_mu += 2;
            }
            c
        })
        .collect::<Vec<_>>();
    assert_eq!(
        journal
            .commit(&mut world, Command::Siltweave(spec))
            .unwrap(),
        Receipt::SiltweaveSettled(SiltweaveReceipt {
            settled_mu: 2,
            source_tiles: 1,
            bank_tiles: 1
        }),
    );
    for (&(x, y), c) in tiles.iter().zip(expected) {
        assert_eq!(world.cell(x, y).unwrap(), c, "native world cell ({x},{y})");
    }
    let encoded = journal.encode();
    assert_eq!(&legacy[..4], b"ABJ1");
    assert_eq!(&encoded[..4], b"ABJ7");
    assert_eq!(
        &encoded[28..legacy.len() - 4],
        &legacy[28..legacy.len() - 4]
    );
    let (mut cold, mut reopened) = Journal::reopen(&encoded).unwrap();
    assert_eq!(cold.encode(), encoded);
    assert_eq!(
        world.canonical_bytes().unwrap(),
        reopened.canonical_bytes().unwrap()
    );
    journal.advance(&mut world).unwrap();
    cold.advance(&mut reopened).unwrap();
    assert_eq!(
        world.canonical_bytes().unwrap(),
        reopened.canonical_bytes().unwrap()
    );
    assert_eq!(journal.encode(), cold.encode());
}
