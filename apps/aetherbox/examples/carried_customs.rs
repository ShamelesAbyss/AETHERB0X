// SPDX-License-Identifier: Apache-2.0
//! Follow one motif through the two backups made by three_generations.
//! This example opens both histories read-only and writes only to stdout.

use aetherbox::{carried_customs::CarriedCustoms, journal::Journal, kinship::FamilyChange, World};
use std::{collections::BTreeSet, error::Error, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let dir = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("usage: carried_customs <directory created by three_generations>")?,
    );
    println!("THE DAWN STITCH   ·   Watershed 9181   ·   Tick 680");
    println!("Follow the oldest pattern each household could pass on by adoption.");
    for (file, label, expected_tick) in [
        (
            "three-generations.abj",
            "Expansion paused from tick 120 to 640",
            679,
        ),
        ("continuous-expansion.abj", "Expansion continued", 135),
    ] {
        let bytes = fs::read(dir.join(file))?;
        let (journal, world) = Journal::reopen(&bytes)?;
        if world.seed() != 9181 || world.tick() != 680 {
            return Err("Expected the paired Watershed histories at tick 680".into());
        }
        let state = world.canonical_bytes()?;
        let customs = world
            .carried_customs()
            .ok_or("No complete family register")?;
        if customs.omitted_events != 0
            || !customs.traditions.get(&6).is_some_and(|line| {
                line.events.iter().any(|event| {
                    event.tick == expected_tick
                        && matches!(event.change, FamilyChange::Founded { resident: 14, .. })
                })
            })
        {
            return Err("The expected founding of Cairnreach is missing".into());
        }
        println!("\n{label}");
        check_pair(&customs, expected_tick == 679)?;
        tell(&world, &customs);
        assert!(world.canonical_bytes()? == state);
        assert_eq!(journal.encode(), bytes);
        let (_, cold) = Journal::reopen(&bytes)?;
        assert_eq!(cold.carried_customs().as_ref(), Some(&customs));
    }
    println!("\nOnly Cairnford passed Krag’s Dawn on locally in either history.");
    println!("A longer journey and a longer line of guardians can lead to different maps.");
    Ok(())
}

fn check_pair(customs: &CarriedCustoms, paused: bool) -> Result<(), Box<dyn Error>> {
    let dawn = &customs.traditions[&6];
    let thorn = customs.carriers.get(&22).ok_or("Missing Thorn")?;
    let fir = customs.traditions.get(&5).ok_or("Missing Hilda's line")?;
    let expected = if paused {
        (2, 3, Some(18))
    } else {
        (3, 2, Some(6))
    };
    if (
        dawn.living_towns(),
        dawn.deepest_living,
        thorn.person.guardian,
    ) != expected
        || thorn.root != 6
        || dawn.motif != "Dawn"
        || dawn.towns.values().filter(|t| t.taught > 0).count() != 1
        || fir.living_towns() != 1
        || !fir
            .events
            .iter()
            .any(|e| e.tick == 224 && matches!(e.change, FamilyChange::Loss { resident: 12 }))
    {
        return Err("Unexpected adoption or loss history for this pair".into());
    }
    if !paused
        && (!customs.traditions.contains_key(&23)
            || !customs
                .traditions
                .get(&27)
                .is_some_and(|t| t.motif == dawn.motif))
    {
        return Err("Expected independent lines for Ulf and Fald".into());
    }
    Ok(())
}

fn tell(world: &World, customs: &CarriedCustoms) {
    let town = |id| world.town_name(id).expect("recorded town");
    let name = |id| format!("{} #{id}", customs.carriers[&id].person.name);
    for root in [6, 5] {
        let line = &customs.traditions[&root];
        println!(
            "  {} · {} · towns with living carriers {} · deepest generation {}",
            name(root),
            line.motif,
            line.living_towns(),
            line.deepest_living
        );
        for (&id, local) in &line.towns {
            let holders = local
                .living
                .iter()
                .copied()
                .map(name)
                .collect::<Vec<_>>()
                .join(", ");
            if !holders.is_empty() {
                println!("    {} · {holders}", town(id));
                if local.taught > 0 {
                    println!(
                        "      Learned here by {} · {} of them live here now",
                        local.taught, local.local_learners
                    );
                }
            } else if let Some(exit) = local.last_exit {
                match exit.change {
                    FamilyChange::Loss { resident } => println!(
                        "    {} · last carrier {} lost at tick {}",
                        town(id),
                        name(resident),
                        exit.tick
                    ),
                    FamilyChange::Founded { resident, .. }
                    | FamilyChange::Landed { resident, .. } => println!(
                        "    {} · {} took the pattern to {} at tick {}",
                        town(id),
                        name(resident),
                        town(exit.town),
                        exit.tick
                    ),
                    _ => unreachable!(),
                }
            }
        }
    }
    let thorn = &customs.carriers[&22];
    println!(
        "  {} · adopted at tick {} by {} · generation {}",
        name(22),
        thorn.person.entered,
        name(thorn.person.guardian.unwrap()),
        thorn.generation
    );
    let dawn = &customs.traditions[&6];
    let designs: BTreeSet<_> = customs
        .traditions
        .values()
        .filter(|line| line.motif == dawn.motif)
        .flat_map(|line| line.towns.iter())
        .filter_map(|(id, local)| (!local.living.is_empty()).then_some(*id))
        .collect();
    println!(
        "  {} towns show a Dawn · {} carry Krag’s Dawn",
        designs.len(),
        dawn.living_towns()
    );
    let mut first = true;
    for carrier in customs.carriers.values() {
        let p = &carrier.person;
        if p.born && p.guardian.is_none() {
            if let Some(home) = p.home.filter(|home| *home != p.origin) {
                if first {
                    println!("  Travellers born without a recorded guardian");
                    first = false;
                }
                println!(
                    "    {} · {} → {} · independent {}",
                    name(p.id),
                    town(p.origin),
                    town(home),
                    customs.traditions[&p.id].motif
                );
            }
        }
    }
}
