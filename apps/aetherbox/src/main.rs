#![forbid(unsafe_code)]

use aetherbox::{
    replay, trial_log,
    view::{build_frame, reference_png, Camera},
    Input, Preset, Tool, World,
};
use eidolith::entropy::EntropyMaterial as M;
use std::{
    error::Error,
    ffi::OsString,
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::Path,
};

const USAGE: &str = "usage: aetherbox <replay-output> [seed] [reference-map.png] [quads.abq1]\n       aetherbox script <preset> <side> <seed> <ticks> <input.txt> <replay-output> [reference-map.png] [quads.abq1]";
const MAX_SCRIPT: u64 = 1024 * 1024;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let (state, seed, files) = if args.first().is_some_and(|v| v == "script") {
        if !(7..=9).contains(&args.len()) {
            return Err(USAGE.into());
        }
        let preset = parse_preset(&args[1])?;
        let side = args[2].to_string_lossy().parse()?;
        let seed = args[3].to_string_lossy().parse()?;
        let ticks = args[4].to_string_lossy().parse()?;
        let log = parse_log(Path::new(&args[5]))?;
        (replay(seed, preset, side, ticks, &log)?, seed, &args[6..])
    } else {
        if !(1..=4).contains(&args.len()) {
            return Err(USAGE.into());
        }
        let seed = args
            .get(1)
            .map(|v| v.to_string_lossy().parse())
            .transpose()?
            .unwrap_or(4507);
        let state = replay(seed, Preset::Continents, 32, 1_000, &trial_log())?;
        output(&state, seed, &args[0], args.get(2), args.get(3))?;
        return Ok(());
    };
    output(&state, seed, &files[0], files.get(1), files.get(2))
}

fn parse_preset(raw: &OsString) -> Result<Preset, Box<dyn Error>> {
    Ok(match raw.to_str() {
        Some("continents") => Preset::Continents,
        Some("archipelago") => Preset::Archipelago,
        Some("ring") => Preset::Ring,
        Some("box") => Preset::BoxWorld,
        Some("wasteland") => Preset::Wasteland,
        Some("custom") => Preset::Custom,
        _ => return Err("unknown preset".into()),
    })
}

fn parse_log(path: &Path) -> Result<Vec<Input>, Box<dyn Error>> {
    let file = File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err("input must be a regular file".into());
    }
    let mut script = String::new();
    file.take(MAX_SCRIPT + 1).read_to_string(&mut script)?;
    if script.len() as u64 > MAX_SCRIPT {
        return Err("input exceeds 1 MiB".into());
    }
    script
        .lines()
        .enumerate()
        .filter_map(|(i, line)| {
            let trimmed = line.split('#').next().unwrap_or_default().trim();
            (!trimmed.is_empty()).then_some((i, trimmed))
        })
        .map(|(i, line)| parse_op(line).map_err(|err| format!("line {}: {err}", i + 1).into()))
        .collect()
}

fn parse_op(line: &str) -> Result<Input, Box<dyn Error>> {
    let tokens: Vec<_> = line.split_ascii_whitespace().take(5).collect();
    let [tick, x, y, name] = tokens.as_slice() else {
        return Err("expected tick x y power".into());
    };
    let tool = match *name {
        "raise" => Tool::Raise,
        "lower" => Tool::Lower,
        "rain" => Tool::Rain,
        "quench" => Tool::Quench,
        "ignite" => Tool::Ignite,
        "lava" => Tool::Lava,
        "bloom" => Tool::Bloom,
        "blight" => Tool::Blight,
        "soil" => Tool::Paint(M::Soil),
        "sand" => Tool::Paint(M::Sand),
        "forest" => Tool::Paint(M::Timber),
        "stone" => Tool::Paint(M::Stone),
        _ => return Err("unknown power".into()),
    };
    Ok(Input {
        tick: tick.parse()?,
        x: x.parse()?,
        y: y.parse()?,
        tool,
    })
}

fn output(
    state: &World,
    seed: u64,
    snapshot: &OsString,
    preview: Option<&OsString>,
    quads: Option<&OsString>,
) -> Result<(), Box<dyn Error>> {
    let bytes = state.canonical_bytes()?;
    write_new(snapshot, &bytes)?;
    let pane = [512, 512];
    let camera = Camera::fit(state.side(), pane);
    if let Some(preview) = preview {
        let pixels = reference_png(state.side(), camera, pane, seed, |x, y| state.cell(x, y))
            .ok_or("invalid reference viewport")?;
        write_new(preview, &pixels)?;
    }
    if let Some(quads) = quads {
        let frame = build_frame(state.side(), camera, pane, |x, y| state.cell(x, y));
        let mut data = Vec::with_capacity(16 + frame.len() * 68);
        data.extend_from_slice(b"ABQ1");
        for word in [u32::from(pane[0]), u32::from(pane[1]), frame.len() as u32] {
            data.extend_from_slice(&word.to_le_bytes());
        }
        for q in frame {
            for v in [
                q.x0, q.y0, q.x1, q.y1, q.u0, q.v0, q.u1, q.v1, q.tr, q.tg, q.tb, q.ta, q.br, q.bg,
                q.bb, q.ba,
            ] {
                data.extend_from_slice(&v.to_le_bytes());
            }
            data.extend_from_slice(&q.flags.to_le_bytes());
        }
        write_new(quads, &data)?;
    }
    println!(
        "seed={seed} side={} tick={} state_bytes={}",
        state.side(),
        state.tick(),
        bytes.len()
    );
    Ok(())
}

fn write_new(path: &OsString, bytes: &[u8]) -> std::io::Result<()> {
    OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?
        .write_all(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn command_parser_rejects_malformed_and_unsupported_inputs() {
        assert!(matches!(
            parse_op("3 11 12 forest").unwrap().tool,
            Tool::Paint(M::Timber)
        ));
        assert!(parse_op("3 -1 5 rain").is_err());
        assert!(parse_op("3 1 5 noop").is_err());
        assert!(parse_op("3 1 5 rain more").is_err());
    }
}
