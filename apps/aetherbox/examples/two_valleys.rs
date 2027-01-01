//! Reproducible unattended play. All setup uses accepted tick-zero commands.
//! Optional first argument is a new directory for Android-compatible ABJ files.
use aetherbox::{
    chronicle::TICKS_PER_YEAR,
    civilizations::{Culture, Decree},
    journal::{Command, Journal},
    Preset, Ruleset, Tool, World,
};
use eidolith::entropy::EntropyMaterial;
use std::{error::Error, fs, path::PathBuf, time::Instant};

fn main() -> Result<(), Box<dyn Error>> {
    let folder = std::env::args_os().nth(1).map(PathBuf::from);
    if let Some(path) = &folder {
        fs::create_dir(path)?;
    }
    let seed = 7433;
    let preset = Preset::BoxWorld;
    let mut world = World::new_with_ruleset(seed, preset, 32, Ruleset::V020)?;
    let mut journal = Journal::new_with_ruleset(seed, preset, 32, Ruleset::V020)?;

    // One wooded valley, one rocky ridge, seven tiles between town centers.
    for (x0, culture) in [(12u16, Culture::Verdant), (19, Culture::Stonekin)] {
        for y in 13u16..=19 {
            for x in x0 - 3..=x0 + 3 {
                let surface = match (x + y * 5) % 7 {
                    0 => EntropyMaterial::Timber,
                    1 => EntropyMaterial::Stone,
                    2 | 3 if x0 == 12 => EntropyMaterial::Timber,
                    2 | 3 => EntropyMaterial::Stone,
                    _ => EntropyMaterial::Soil,
                };
                journal.commit(
                    &mut world,
                    Command::Terrain {
                        x,
                        y,
                        tool: Tool::Paint(surface),
                    },
                )?;
            }
        }
        journal.commit(
            &mut world,
            Command::Found {
                x: x0,
                y: 16,
                culture,
            },
        )?;
    }

    let mut last = None;
    let mut fork = None;
    let years = 256;
    let start = Instant::now();
    for tick in 0..=years * TICKS_PER_YEAR {
        if tick > 0 {
            journal.advance(&mut world)?;
        }
        let civ = world.civilizations();
        let relation = civ.relation(1, 2).unwrap();
        let counts = [civ.towns()[0].residents, civ.towns()[1].residents];
        if last != Some((relation, counts)) || tick % 1024 == 0 {
            println!(
                "tick {tick:5}  {}  residents {counts:?}  houses {:?}  food {:?}",
                if counts.contains(&0) {
                    "No contact".to_owned()
                } else {
                    format!("{relation:?}")
                },
                [civ.towns()[0].houses, civ.towns()[1].houses],
                [civ.towns()[0].food, civ.towns()[1].food]
            );
        }
        last = Some((relation, counts));
        if tick == 688 {
            fork = Some(journal.encode());
        }
        if matches!(tick, 0 | 64 | 688 | 704) || tick == years * TICKS_PER_YEAR {
            if let Some(path) = &folder {
                fs::write(path.join(format!("valley-{tick:04}.abj")), journal.encode())?;
            }
        }
    }
    let elapsed = start.elapsed();
    let saved = journal.encode();
    let state = world.canonical_bytes()?;
    let history = world.chronicle_for_journal(&journal);
    println!("{history}");
    let replay_start = Instant::now();
    let (restored, cold) = Journal::reopen(&saved)?;
    assert_eq!(restored.encode(), saved);
    assert!(cold.canonical_bytes()? == state);
    assert_eq!(cold.chronicle_for_journal(&restored), history);
    println!("Seed {seed} on 32 × 32. {years} civic years in {} ticks. {} ABJ bytes. Exact cold replay verified.",world.tick(),saved.len());
    println!(
        "Host elapsed {:.3}s, {:.1} ticks/s. Cold replay and checks {:.3}s.",
        elapsed.as_secs_f64(),
        world.tick() as f64 / elapsed.as_secs_f64(),
        replay_start.elapsed().as_secs_f64()
    );
    compare_alliance(
        &fork.expect("the branch point was reached"),
        folder.as_deref(),
    )?;
    Ok(())
}

/// Replay the exact same crisis with and without a single intervention.
/// No further commands are issued on either branch.
fn compare_alliance(fork: &[u8], folder: Option<&std::path::Path>) -> Result<(), Box<dyn Error>> {
    for ally in [false, true] {
        let (mut j, mut w) = Journal::reopen(fork)?;
        let label = if ally { "Alliance" } else { "Untouched" };
        if ally {
            j.commit(
                &mut w,
                Command::Decree {
                    a: 1,
                    b: 2,
                    kind: Decree::Alliance,
                },
            )?;
        }
        for tick in 688..=1100 {
            if tick > 688 {
                j.advance(&mut w)?;
            }
            if matches!(tick, 688 | 704 | 744 | 1024 | 1048 | 1100) {
                let civ = w.civilizations();
                let (l, r) = (civ.towns()[0], civ.towns()[1]);
                let relation = if l.residents == 0 || r.residents == 0 {
                    "No contact".to_owned()
                } else {
                    format!("{:?}", civ.relation(1, 2).unwrap())
                };
                println!(
                    "{label} | tick {tick} | {relation} | residents [{}, {}] | food [{}, {}]",
                    l.residents, r.residents, l.food, r.food
                );
            }
            if ally && matches!(tick, 688 | 1100) {
                let bytes = j.encode();
                let (restored, cold) = Journal::reopen(&bytes)?;
                assert_eq!(restored.encode(), bytes);
                assert!(cold.canonical_bytes()? == w.canonical_bytes()?);
                assert_eq!(cold.chronicle_text(), w.chronicle_text());
                if let Some(path) = folder {
                    fs::write(path.join(format!("alliance-{tick:04}.abj")), bytes)?;
                }
                println!("Alliance save at tick {tick} verified by exact cold replay.");
            }
        }
    }
    Ok(())
}
