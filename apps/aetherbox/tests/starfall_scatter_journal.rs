//! Native fictional Starfall Scatter used as an explicitly opt-in ABJ action.
use aetherbox::{
    bestiary::Kind,
    journal::{Brush, Command, Journal, Receipt},
    powers::{BrushShape, Direction, Intensity, Power},
    Preset, World,
};

#[test]
fn same_public_cut_and_only_actual_bowl_animals_scatter_then_cold_replay_is_exact() {
    let mut w = World::new(4507, Preset::BoxWorld, 64).unwrap();
    let mut j = Journal::new(4507, Preset::BoxWorld, 64).unwrap();
    let (x, y) = (24, 26);
    let Receipt::Spawn(stag) = j
        .commit(
            &mut w,
            Command::Spawn {
                x,
                y,
                kind: Kind::VerdantStag,
            },
        )
        .unwrap()
    else {
        panic!("no native stag");
    };
    let before = j.encode();
    let (mut legacy_j, mut legacy) = Journal::reopen(&before).unwrap();
    let brush = Brush {
        shape: BrushShape::Scatter,
        radius: 4,
        intensity: Intensity::Steady,
    };
    let Receipt::Power(old) = legacy_j
        .commit(
            &mut legacy,
            Command::Power {
                x,
                y,
                power: Power::Starfall,
                direction: Direction::North,
                brush: Some(brush),
            },
        )
        .unwrap()
    else {
        panic!("legacy not ready");
    };
    let invalid = Brush { radius: 7, ..brush };
    assert!(j
        .commit(
            &mut w,
            Command::StarfallScatter {
                x,
                y,
                brush: invalid
            }
        )
        .is_err());
    assert_eq!(j.encode(), before);
    let Receipt::StarfallScattered(new) = j
        .commit(&mut w, Command::StarfallScatter { x, y, brush })
        .unwrap()
    else {
        panic!("no native scatter");
    };
    assert_eq!(old, new.terrain);
    assert!(new.bowl_tiles > 0 && new.terrain.changed > new.bowl_tiles);
    assert_eq!(new.animals.moved, 1);
    let old_stag = legacy.bestiary().get(stag).unwrap();
    let new_stag = w.bestiary().get(stag).unwrap();
    assert_eq!((old_stag.x, old_stag.y), (x, y));
    assert_eq!((new_stag.x, new_stag.y), (x, y - 1));
    assert_eq!(w.animal_previous_tile(stag), Some((x, y)));
    assert_eq!(
        (new_stag.health, new_stag.age_ticks, new_stag.energy),
        (old_stag.health, old_stag.age_ticks, old_stag.energy)
    );
    assert_eq!(
        new_stag.organism().blueprint.genome,
        old_stag.organism().blueprint.genome
    );
    for yy in 0..64 {
        for xx in 0..64 {
            assert_eq!(legacy.cell(xx, yy), w.cell(xx, yy));
        }
    }
    let saved = j.encode();
    let (mut r, mut cold) = Journal::reopen(&saved).unwrap();
    assert_eq!(r.encode(), saved);
    assert_eq!(
        w.canonical_bytes().unwrap(),
        cold.canonical_bytes().unwrap()
    );
    for _ in 0..4 {
        j.advance(&mut w).unwrap();
        r.advance(&mut cold).unwrap();
        assert_eq!(
            w.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
    }
}
