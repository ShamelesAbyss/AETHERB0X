//! Headless scale gate: live indexed rows and subsystem coexistence, not a
//! benchmark or a claim that ten thousand actors advance each tick.
use aetherbox::{
    civilizations::Culture,
    journal::{Command, Journal, Receipt},
    population::{ActorView, Lod, MAX_ADVANCED_PER_TICK, MAX_PROBES_PER_TICK},
    powers::Direction,
    skyfronts::{FrontKind, FrontSpec},
    Preset, Ruleset, World,
};

const SIDE: u16 = 64;
const SEED: u64 = 4507;
const ACTORS: u16 = 10_000;
const PRESET: Preset = Preset::BoxWorld;
type Tile = (u16, u16);

fn sites(w: &World) -> [Tile; 2] {
    let safe = |x, y| {
        w.cell(x, y).is_some_and(|c| {
            c.material.is_solid()
                && c.water_mu == 0
                && c.ice_mu == 0
                && c.lava_mu == 0
                && !c.burning
                && c.temp_d10 <= 420
        })
    };
    let home = (12..30)
        .flat_map(|y| (12..30).map(move |x| (x, y)))
        .find(|&(x, y)| safe(x, y))
        .unwrap();
    let other = (34..52)
        .flat_map(|y| (34..52).map(move |x| (x, y)))
        .find(|&(x, y)| safe(x, y))
        .unwrap();
    [home, other]
}

fn living(w: &World) -> Vec<ActorView> {
    let p = w.population().unwrap();
    let mut indexed = Vec::new();
    for ry in 0..4 {
        for rx in 0..4 {
            for a in p.region_actors(rx, ry).unwrap() {
                assert!(a.health > 0);
                assert_eq!((a.x / 16, a.y / 16), (u16::from(rx), u16::from(ry)));
                indexed.push(a);
            }
        }
    }
    indexed.sort_unstable_by_key(|a| a.id);
    assert!(indexed.windows(2).all(|pair| pair[0].id < pair[1].id));
    assert_eq!(indexed.len(), p.len());
    assert_eq!(
        indexed.len(),
        (1..=p.assigned_rows() as u32)
            .filter(|&id| p.actor(id).unwrap().health > 0)
            .count()
    );
    indexed
}

#[test]
fn ten_thousand_live_rows_share_real_cultures_and_weather_then_reload_exactly() {
    replay_living_realm(Ruleset::V010);
}

#[test]
fn ten_thousand_live_rows_in_abj8_reload_exactly() {
    replay_living_realm(Ruleset::V020);
}

fn replay_living_realm(ruleset: Ruleset) {
    let mut w = World::new_with_ruleset(SEED, PRESET, SIDE, ruleset).unwrap();
    let mut journal = Journal::new_with_ruleset(SEED, PRESET, SIDE, ruleset).unwrap();
    assert_eq!(
        journal
            .commit(&mut w, Command::Populate { requested: ACTORS })
            .unwrap(),
        Receipt::Populated(ACTORS)
    );
    let initial = living(&w);
    assert_eq!(initial.len(), usize::from(ACTORS));
    assert_eq!(initial.first().unwrap().id, 1);
    assert_eq!(initial.last().unwrap().id, u32::from(ACTORS));
    let homes = sites(&w);
    for (i, ((x, y), culture)) in homes
        .into_iter()
        .zip([Culture::Dawnfolk, Culture::Stonekin])
        .enumerate()
    {
        assert_eq!(
            journal
                .commit(&mut w, Command::Found { x, y, culture })
                .unwrap(),
            Receipt::Found(i as u32 + 1)
        );
    }
    let (x, y) = (25..38)
        .flat_map(|y| (27..37).map(move |x| (x, y)))
        .find(|&(x, y)| {
            homes
                .into_iter()
                .all(|(a, b)| a.abs_diff(x) + b.abs_diff(y) > 9)
                && (x..=x + 5).all(|x| {
                    w.cell(x, y).is_some_and(|c| {
                        c.material.is_solid()
                            && c.water_mu == 0
                            && c.ice_mu == 0
                            && c.lava_mu == 0
                            && !c.burning
                    })
                })
        })
        .unwrap();
    assert!(matches!(
        journal
            .commit(
                &mut w,
                Command::Skyfront(FrontSpec {
                    x,
                    y,
                    direction: Direction::East,
                    kind: FrontKind::Rain,
                    half_width: 0,
                    steps: 6
                })
            )
            .unwrap(),
        Receipt::Skyfront(_)
    ));
    assert_eq!(
        journal
            .commit(
                &mut w,
                Command::PopulationLod {
                    rx: (x / 16) as u8,
                    ry: (y / 16) as u8,
                    lod: Lod::Detail
                }
            )
            .unwrap(),
        Receipt::LodSet
    );

    let mut observed_movement = 0;
    let mut deaths = 0;
    for _ in 0..4 {
        journal.advance(&mut w).unwrap();
        let r = w.population_report();
        assert!(r.advanced <= MAX_ADVANCED_PER_TICK && r.probed <= MAX_PROBES_PER_TICK);
        assert!(r.advanced <= r.probed && r.moved <= r.advanced);
        assert!(r.advanced > 0);
        observed_movement += r.moved;
        deaths += r.died;
    }
    assert!(observed_movement > 0);
    let live = living(&w);
    assert_eq!(live.len() + deaths, initial.len());
    assert!(live
        .iter()
        .zip(&initial)
        .any(|(a, b)| a.id == b.id && (a.x, a.y) != (b.x, b.y)));
    assert_eq!(w.skyfronts().unwrap().totals().rain_mu, 720);
    assert_eq!(w.civilizations().towns().len(), 2);
    assert!(w.civilizations().towns().iter().all(|t| t.residents > 0));
    assert_eq!(w.civilizations().towns()[0].culture, Culture::Dawnfolk);
    assert_eq!(w.civilizations().towns()[1].culture, Culture::Stonekin);

    let bytes = journal.encode();
    assert_eq!(&bytes[..4] == b"ABJ8", ruleset == Ruleset::V020);
    let (mut replay, mut cold) = Journal::reopen(&bytes).unwrap();
    assert_eq!(replay.encode(), bytes);
    assert_eq!(
        w.canonical_bytes().unwrap(),
        cold.canonical_bytes().unwrap()
    );
    assert_eq!(live, living(&cold));
    for _ in 0..3 {
        journal.advance(&mut w).unwrap();
        replay.advance(&mut cold).unwrap();
        assert_eq!(w.population_report(), cold.population_report());
        assert_eq!(
            w.canonical_bytes().unwrap(),
            cold.canonical_bytes().unwrap()
        );
        assert_eq!(journal.encode(), replay.encode());
    }
    assert_eq!(living(&w), living(&cold));
    assert_eq!(w.skyfronts().unwrap().totals().rain_mu, 1080);
    assert!(w.skyfronts().unwrap().fronts().is_empty());
    eprintln!("mass living realm: initial_live={} checkpoint_live={} next_3_live={} first_4_tick_moves={} first_4_tick_deaths={} rain_mu={} cultures=2",initial.len(),live.len(),w.population().unwrap().len(),observed_movement,deaths,w.skyfronts().unwrap().totals().rain_mu);
}

#[test]
fn abj8_128_world_preserves_population_through_every_lod_and_cold_resume() {
    const WIDE: u16 = 128;
    const TICKS_PER_LOD: usize = 24;
    let mut world = World::new_with_ruleset(SEED, PRESET, WIDE, Ruleset::V020).unwrap();
    let mut journal = Journal::new_with_ruleset(SEED, PRESET, WIDE, Ruleset::V020).unwrap();
    assert_eq!(
        journal
            .commit(&mut world, Command::Populate { requested: ACTORS })
            .unwrap(),
        Receipt::Populated(ACTORS)
    );
    let pop = world.population().unwrap();
    let (rx, ry) = (0u8..8)
        .flat_map(|y| (0u8..8).map(move |x| (x, y)))
        .max_by_key(|&(x, y)| pop.region_actors(x, y).unwrap().count())
        .unwrap();
    assert!(pop.region_actors(rx, ry).unwrap().count() > 0);
    let mut deaths = 0;
    let mut moves = 0;
    let mut resumed: Option<(Journal, World)> = None;

    for lod in [
        Lod::Detail,
        Lod::Local,
        Lod::Broad,
        Lod::Dormant,
        Lod::Detail,
    ] {
        let command = Command::PopulationLod { rx, ry, lod };
        let ids_before = actor_rows(&world);
        assert_eq!(
            journal.commit(&mut world, command).unwrap(),
            Receipt::LodSet
        );
        // A scheduling decision must not directly change any creature.
        assert_eq!(ids_before, actor_rows(&world));
        if let Some((other_journal, other_world)) = &mut resumed {
            assert_eq!(
                other_journal.commit(other_world, command).unwrap(),
                Receipt::LodSet
            );
        }

        for _ in 0..TICKS_PER_LOD {
            journal.advance(&mut world).unwrap();
            let report = world.population_report();
            assert!(report.moved <= report.advanced);
            assert!(report.advanced <= MAX_ADVANCED_PER_TICK);
            assert!(report.advanced <= report.probed && report.probed <= MAX_PROBES_PER_TICK);
            deaths += report.died;
            moves += report.moved;
            assert_eq!(
                world.population().unwrap().len() + deaths,
                usize::from(ACTORS)
            );
            if let Some((other_journal, other_world)) = &mut resumed {
                other_journal.advance(other_world).unwrap();
                assert_eq!(report, other_world.population_report());
            }
        }

        if let Some((other_journal, other_world)) = &resumed {
            assert_eq!(journal.encode(), other_journal.encode());
            assert_eq!(
                world.canonical_bytes().unwrap(),
                other_world.canonical_bytes().unwrap()
            );
            assert_eq!(actor_rows(&world), actor_rows(other_world));
        } else if lod == Lod::Broad {
            let bytes = journal.encode();
            assert_eq!(&bytes[..4], b"ABJ8");
            let (other_journal, other_world) = Journal::reopen(&bytes).unwrap();
            assert_eq!(bytes, other_journal.encode());
            assert_eq!(
                world.canonical_bytes().unwrap(),
                other_world.canonical_bytes().unwrap()
            );
            assert_eq!(actor_rows(&world), actor_rows(&other_world));
            resumed = Some((other_journal, other_world));
        }
    }
    assert!(resumed.is_some() && moves > 0);
    eprintln!(
        "128x128 ABJ8 LOD replay: assigned={ACTORS} ticks={} moves={moves} deaths={deaths} alive={}",
        5 * TICKS_PER_LOD,
        world.population().unwrap().len(),
    );
}

fn actor_rows(world: &World) -> Vec<ActorView> {
    let pop = world.population().unwrap();
    assert_eq!(pop.assigned_rows(), usize::from(ACTORS));
    (1..=u32::from(ACTORS))
        .map(|id| {
            let actor = pop.actor(id).expect("stable population row");
            assert_eq!(actor.id, id);
            actor
        })
        .collect()
}
