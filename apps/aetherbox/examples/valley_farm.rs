//! Ordinary Watershed play, with the only settlement sited on fertile ground.
use aetherbox::{
    chronicle::TICKS_PER_YEAR,
    civilizations::Culture,
    crop_plots::CropEvent,
    journal::{Command, Journal},
    Preset, Ruleset, World,
};
use eidolith::entropy::EntropyMaterial;
use std::{error::Error, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().collect();
    let seed = args
        .get(1)
        .map_or(9181, |v| v.to_str().unwrap().parse::<u64>().unwrap());
    let side = 32;
    let mut w = World::new_with_ruleset(seed, Preset::Watershed, side, Ruleset::V020)?;
    let mut j = Journal::new_with_ruleset(seed, Preset::Watershed, side, Ruleset::V020)?;
    let mut candidates = vec![];
    for x in 3..side - 3 {
        for y in 3..side - 3 {
            let mut soil = 0;
            for a in x - 2..=x + 2 {
                for b in y - 2..=y + 2 {
                    let c = w.cell(a, b).unwrap();
                    if c.material == EntropyMaterial::Soil
                        && c.soil_moisture_mu >= 260
                        && c.water_mu == 0
                        && (120..=320).contains(&c.temp_d10)
                    {
                        soil += 1;
                    }
                }
            }
            let c = w.cell(x, y).unwrap();
            if c.material == EntropyMaterial::Soil && c.water_mu == 0 {
                candidates.push((soil, x, y));
            }
        }
    }
    let (_, x, y) = candidates.into_iter().max().unwrap();
    j.commit(
        &mut w,
        Command::Found {
            x,
            y,
            culture: Culture::Dawnfolk,
        },
    )?;
    println!("Seed {seed}  ·  Dawnfolk at {x}, {y}");
    let mut crops = 0;
    let mut gross = 0;
    let mut peak = 0;
    let start = std::time::Instant::now();
    for tick in 1..=256 * TICKS_PER_YEAR {
        j.advance(&mut w)?;
        for r in w.crop_receipts().rev().take_while(|r| r.tick == tick) {
            if r.event == CropEvent::Harvested {
                crops += 1;
                gross += u64::from(r.food);
            }
        }
        let town = w.civilizations().towns()[0];
        peak = peak.max(town.residents);
        if tick % 1024 == 0 {
            println!(
                "{tick}  ·  {} residents  ·  {} food  ·  {crops} harvests",
                town.residents, town.food
            );
        }
    }
    let state = w.canonical_bytes()?;
    let history = w.chronicle_text();
    let bytes = j.encode();
    let elapsed = start.elapsed().as_secs_f64();
    let (_, w2) = Journal::reopen(&bytes)?;
    assert!(w2.canonical_bytes()? == state);
    assert_eq!(history, w2.chronicle_text());
    println!("Peak {peak} residents  ·  {gross} gross food from {crops} harvests  ·  {elapsed:.3}s host run  ·  cold replay verified");
    println!("{history}");
    if let Some(name) = args.get(2) {
        use std::io::Write;
        fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(PathBuf::from(name))?
            .write_all(&bytes)?;
    }
    Ok(())
}
