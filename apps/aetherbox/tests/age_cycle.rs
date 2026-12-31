use aetherbox::{
    journal::{Command, Journal, Receipt},
    powers::Age,
    Preset, World,
};

#[test]
fn optional_ages_advance_on_exact_world_ticks_and_replay() {
    let (seed, side, preset) = (83, 16, Preset::Ring);
    let mut warm = World::new(seed, preset, side).unwrap();
    let mut j = Journal::new(seed, preset, side).unwrap();
    assert_eq!(warm.age_cycle(), None);
    assert_eq!(
        j.commit(&mut warm, Command::AgeCycle(true)).unwrap(),
        Receipt::AgeCycle(true)
    );
    assert_eq!(warm.age_cycle(), Some(96));
    for _ in 0..95 {
        j.advance(&mut warm).unwrap();
    }
    assert_eq!(warm.age(), Age::Stillglass);
    let mid = j.encode();
    let (mut fork_j, mut fork) = Journal::reopen(&mid).unwrap();
    fork_j.commit(&mut fork, Command::AgeCycle(false)).unwrap();
    fork_j.advance(&mut fork).unwrap();
    assert_eq!(fork.age(), Age::Stillglass);
    j.advance(&mut warm).unwrap();
    assert_eq!(warm.age(), Age::Veilrain);
    assert_eq!(warm.age_cycle(), Some(192));
    assert!(warm
        .age_changes()
        .any(|e| e.tick == 96 && e.next == Age::Veilrain));
    let (_, cold) = Journal::reopen(&j.encode()).unwrap();
    assert_eq!(
        warm.canonical_bytes().unwrap(),
        cold.canonical_bytes().unwrap()
    );
}
