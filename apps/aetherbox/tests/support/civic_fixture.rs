//! Delayed native founding and ordinary paid expansion test inputs.
use aetherbox::{
    civilizations::Culture,
    journal::{Command, Journal, Receipt},
    Preset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;

#[path = "migrant_tools.rs"]
mod migrant_tools;
use migrant_tools::{edit, SITE};
pub(crate) use migrant_tools::HOME;

pub(crate) const CASES: [(u64, u64, u16); 9] = [
        (2, 24, 0),
        (2, 25, 0),
        (2, 26, 0),
        (2, 24, 1),
        (2, 25, 2),
        (3, 24, 0),
        (3, 25, 1),
        (4507, 24, 0),
        (4507, 26, 2),
    ];

pub(crate) fn renew(j: &mut Journal, w: &mut World, pattern: u16) {
    // Three deterministic husbandry rhythms applied to both branches.
    // Alter resources through actual terrain actions, never residents/IDs.
    for y in 13u16..=19 {
        for x in 7u16..=13 {
            if x.abs_diff(HOME.0) + y.abs_diff(HOME.1) <= 3 {
                let m = if pattern == 2 && (x + y) % 3 == 0 {
                    EntropyMaterial::Soil
                } else {
                    EntropyMaterial::Timber
                };
                edit(j, w, x, y, Tool::Paint(m));
            }
        }
    }
}

// The birth stage precedes council and follows the older citizens' movement.
pub(crate) fn late_founder(seed: u64, founding_tick: u64, pattern: u16) -> (Journal, World) {
    let mut j = Journal::new(seed, Preset::BoxWorld, 32).unwrap();
    let mut w = World::new(seed, Preset::BoxWorld, 32).unwrap();
    while w.tick() < founding_tick {
        j.advance(&mut w).unwrap();
    }
    for x in HOME.0..=SITE.0 {
        edit(
            &mut j,
            &mut w,
            x,
            HOME.1,
            Tool::Paint(EntropyMaterial::Soil),
        );
        while w.cell(x, HOME.1).unwrap().elevation_cm < 600 {
            edit(&mut j, &mut w, x, HOME.1, Tool::Raise);
        }
        while w.cell(x, HOME.1).unwrap().elevation_cm >= 720 {
            edit(&mut j, &mut w, x, HOME.1, Tool::Lower);
        }
    }
    renew(&mut j, &mut w, pattern);
    assert_eq!(
        j.commit(
            &mut w,
            Command::Found {
                culture: Culture::Stonekin,
                x: HOME.0,
                y: HOME.1
            }
        )
        .unwrap(),
        Receipt::Found(1)
    );
    assert_eq!(w.civilizations().towns()[0].residents, 3);
    (j, w)
}

pub(crate) fn assert_no_manual_launch(bytes: &[u8]) {
    // Fixture uses no ETH1 imports and therefore only fixed-size ABJ records.
    // Look at opcodes, not raw byte occurrence inside coordinates/checksum.
    const HEADER: usize = 28;
    const RECORD: usize = 32;
    const CHECKSUM: usize = 4;
    assert_eq!(&bytes[..4], b"ABJ6");
    let count = u32::from_le_bytes(bytes[24..28].try_into().unwrap()) as usize;
    assert_eq!(bytes.len(), HEADER + count * RECORD + CHECKSUM);
    assert!(bytes[HEADER..bytes.len() - CHECKSUM]
        .chunks_exact(RECORD)
        .all(|entry| entry[8] != 47)); // LaunchMigrant: explicit charter only
}
