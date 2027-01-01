// SPDX-License-Identifier: Apache-2.0
//! Compare two First Light histories from the same tick-120 journal.
//! Pass one new directory for two importable Android world backups.
use aetherbox::{
    bestiary::Kind,
    civilizations::Culture,
    journal::{Command, Journal},
    kinship::FamilyChange,
    Preset, Ruleset, World,
};
use std::{error::Error, fs, io::Write, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let usage = "usage: three_generations <new output directory>";
    let mut args = std::env::args_os().skip(1);
    let folder = PathBuf::from(args.next().ok_or(usage)?);
    if args.next().is_some() {
        return Err(usage.into());
    }
    fs::create_dir(&folder)?;
    let fork = first_light()?;
    println!("First Light · seed 9181 · 64 × 64 · shared history through tick 120");
    for (filename, pause) in [
        ("three-generations.abj", true),
        ("continuous-expansion.abj", false),
    ] {
        let (mut journal, mut world) = Journal::reopen(&fork)?;
        for tick in journal.tick()..680 {
            if pause && matches!(tick, 120 | 640) {
                journal.commit(&mut world, Command::SetCivicExpansion(tick == 640))?;
            }
            journal.advance(&mut world)?;
        }

        let people = world.families().ok_or("Missing family records")?;
        let resident = |id| people.iter().find(|p| p.id == id);
        let lost = people.iter().filter(|p| p.lost.is_some()).count();
        let adopted = people.iter().filter(|p| p.guardian.is_some()).count();
        let grandchildren = people
            .iter()
            .filter(|p| {
                p.guardian
                    .and_then(resident)
                    .and_then(|g| g.guardian)
                    .is_some()
            })
            .count();
        if pause {
            assert_eq!(resident(22).unwrap().guardian, Some(18));
            assert_eq!(resident(18).unwrap().guardian, Some(6));
        } else {
            assert_eq!(grandchildren, 0);
        }

        let path = folder.join(filename);
        let bytes = journal.encode();
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?
            .write_all(&bytes)?;
        let saved = fs::read(&path)?;
        assert_eq!(saved, bytes);
        let (restored, cold) = Journal::reopen(&saved)?;
        assert_eq!(restored.encode(), bytes);
        assert_eq!(cold.tick(), 680);
        assert!(cold.canonical_bytes()? == world.canonical_bytes()?);
        assert_eq!(cold.chronicle_text(), world.chronicle_text());
        assert_eq!(cold.families().as_ref(), Some(&people));
        assert_eq!(cold.family_history(), world.family_history());
        let (omitted, events) = cold.family_history().ok_or("Missing household history")?;
        assert_eq!(omitted, 0);
        println!(
            "{} · tick 680 · {} bytes · exact replay passed",
            path.display(),
            bytes.len()
        );
        println!(
            "  towns={} living={} lost={lost} adoptions={adopted} grandchildren={grandchildren}",
            world.civilizations().towns().len(),
            people.len() - lost
        );
        println!("  {} household events", events.len());
        for e in events {
            let town = cold.town_name(e.town).unwrap();
            let person = |id| format!("{} #{id}", resident(id).unwrap().name);
            match e.change {
                FamilyChange::Founded { resident, from } => println!(
                    "  tick {} · {} left {} and founded {town}",
                    e.tick,
                    person(resident),
                    cold.town_name(from).unwrap()
                ),
                FamilyChange::Leadership {
                    previous: Some(old),
                    next: Some(new),
                } => println!(
                    "  tick {} · {} succeeded {} in {town}",
                    e.tick,
                    person(new),
                    person(old)
                ),
                FamilyChange::Loss { resident } => {
                    println!("  tick {} · {town} lost {}", e.tick, person(resident))
                }
                _ => {}
            }
        }
        if pause {
            for id in [6, 18, 22] {
                let p = resident(id).unwrap();
                println!(
                    "  #{} {} · entered at tick {} · {}",
                    id,
                    p.name,
                    p.entered,
                    world.town_name(p.origin).unwrap()
                );
            }
        }
    }
    Ok(())
}

// The accepted tick-zero commands from Android First Light, seed 9181.
// Keep this specific opening reproducible even if the site picker changes.
fn first_light() -> Result<Vec<u8>, Box<dyn Error>> {
    let mut world = World::new_with_ruleset(9181, Preset::Watershed, 64, Ruleset::V020)?;
    let mut journal = Journal::new_with_ruleset(9181, Preset::Watershed, 64, Ruleset::V020)?;
    for (x, y, culture) in [
        (31, 33, Culture::Verdant),
        (34, 29, Culture::Stonekin),
        (28, 29, Culture::Emberborn),
    ] {
        journal.commit(&mut world, Command::Found { x, y, culture })?;
    }
    journal.commit(&mut world, Command::SetCivicExpansion(true))?;
    let wildlife: &[(Kind, &[(u16, u16)])] = &[
        (
            Kind::VerdantStag,
            &[(43, 18), (41, 27), (28, 41), (51, 48), (16, 8)],
        ),
        (Kind::LanternMycelith, &[(35, 30), (36, 47), (20, 53)]),
        (
            Kind::AbyssShoal,
            &[
                (2, 44),
                (0, 53),
                (37, 63),
                (49, 11),
                (61, 23),
                (59, 32),
                (57, 41),
                (5, 54),
            ],
        ),
        (Kind::CrystalGrazer, &[(26, 43), (20, 7), (18, 16)]),
        (Kind::AetherDrift, &[(14, 10), (37, 17), (35, 26)]),
        (Kind::GloomStalker, &[(31, 20), (29, 29)]),
    ];
    for &(kind, sites) in wildlife {
        for &(x, y) in sites {
            journal.commit(&mut world, Command::Spawn { x, y, kind })?;
        }
    }
    for _ in 0..120 {
        journal.advance(&mut world)?;
    }
    Ok(journal.encode())
}
