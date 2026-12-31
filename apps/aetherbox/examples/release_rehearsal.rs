//! Headless controlled fixture on a real generated world. Not renderer,
//! device playback, preset balance or general colony capability evidence.
use aetherbox::{
    bestiary::Kind,
    civilizations::{Culture, Event, EventKind},
    journal::{Brush, Command, Journal, Receipt},
    observatory::Observatory,
    powers::{Age, BrushShape, Direction, Intensity, Power},
    soundscape::{self, SoundEvent},
    Preset, Tool, World,
};
use eidolith::{entropy::EntropyMaterial, resonance_acoustics::write_pcm16_wav};
use std::{error::Error, fs, io, path::PathBuf};

const SEED: u64 = 0x4652_4845_4152_5341;
const SIDE: u16 = 64;
const TICKS: u64 = 120;
const REPORT_CAP: usize = 256 * 1024;
type Check<T> = Result<T, Box<dyn Error>>;
type Tile = (u16, u16);

fn require(ok: bool, label: &'static str) -> Check<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::Other, label).into())
    }
}

fn towns(world: &World) -> Check<[Tile; 4]> {
    // Keep site selection transparent and deterministic. This deliberately
    // gives the doctrine a usable town cluster, not a claim about any seed.
    for y in 4..SIDE - 10 {
        for x in 4..SIDE - 10 {
            let sites = [(x, y), (x + 6, y), (x, y + 6), (x + 6, y + 6)];
            if sites.into_iter().all(|(x, y)| {
                world.cell(x, y).is_some_and(|c| {
                    c.material == EntropyMaterial::Soil
                        && c.vegetation_mu > 0
                        && c.water_mu == 0
                        && c.lava_mu == 0
                        && !c.burning
                        && c.temp_d10 <= 470
                })
            }) {
                return Ok(sites);
            }
        }
    }
    Err("no hydrated four-town starting cluster in rehearsal seed".into())
}

fn wetland(world: &World, sites: &[Tile; 4]) -> Check<Tile> {
    for y in 1..SIDE - 1 {
        for x in 1..SIDE - 1 {
            if sites
                .iter()
                .all(|&(a, b)| a.abs_diff(x) + b.abs_diff(y) >= 9)
                && world.cell(x, y).is_some_and(|c| {
                    c.material == EntropyMaterial::Soil
                        && c.water_mu == 0
                        && c.lava_mu == 0
                        && c.ice_mu < 100
                        && c.soil_moisture_mu >= 100
                        && !c.burning
                        && (-500..=550).contains(&c.temp_d10)
                })
            {
                return Ok((x, y));
            }
        }
    }
    Err("no dry, cool, isolated wetland tile in rehearsal seed".into())
}

fn power(x: u16, y: u16, power: Power, shape: BrushShape, radius: u8) -> Command {
    Command::Power {
        x,
        y,
        power,
        direction: Direction::East,
        brush: Some(Brush {
            shape,
            radius,
            intensity: Intensity::Grand,
        }),
    }
}

fn audio_events(world: &mut World, tick: u64, capture: &mut Vec<SoundEvent>) {
    let live = world.take_sound_events();
    let room = soundscape::MAX_EVENTS.saturating_sub(capture.len());
    for mut event in live.into_iter().take(room) {
        // Compressed staged proof audition; never claim it is timed gameplay.
        event.at_ms = (tick * 25).min(3_400) as u32;
        capture.push(event);
    }
}

fn main() -> Check<()> {
    let mut args = std::env::args_os().skip(1);
    let out: PathBuf = args
        .next()
        .ok_or("usage: release_rehearsal NEW_OUTPUT_DIR [--audio]")?
        .into();
    let with_audio = args.next().map(|arg| arg.to_str() == Some("--audio"));
    require(
        with_audio != Some(false) && args.next().is_none(),
        "expected optional --audio",
    )?;
    require(!out.exists(), "output directory must not already exist")?;
    let preset = Preset::Continents;
    let mut world = World::new(SEED, preset, SIDE)?;
    let mut journal = Journal::new(SEED, preset, SIDE)?;
    let sites = towns(&world)?;
    let (wx, wy) = wetland(&world, &sites)?;
    let mut founding = Vec::new();
    for (culture, (x, y)) in Culture::ALL.into_iter().zip(sites) {
        let receipt = journal.commit(&mut world, Command::Found { x, y, culture })?;
        let Receipt::Found(id) = receipt else {
            return Err("founding produced wrong receipt".into());
        };
        let town = world
            .civilizations()
            .towns()
            .iter()
            .find(|town| town.id == id)
            .ok_or("missing founded town")?;
        require(
            town.culture == culture && (town.x, town.y) == (x, y),
            "town receipt does not match state",
        )?;
        // The chronicle's founding event is independently observed, not inferred
        // from the attempted command.
        require(
            world
                .civilizations()
                .events()
                .any(|e| e.kind == EventKind::Founded && e.town == id),
            "missing founding chronicle record",
        )?;
        founding.push((id, culture, (x, y)));
    }

    // Two deliberately different start resources, recorded as real commands.
    let (x, y) = sites[0];
    journal.commit(
        &mut world,
        Command::Terrain {
            x,
            y,
            tool: Tool::Paint(EntropyMaterial::Timber),
        },
    )?;
    let (x, y) = sites[1];
    journal.commit(
        &mut world,
        Command::Terrain {
            x: x + 1,
            y,
            tool: Tool::Paint(EntropyMaterial::Stone),
        },
    )?;
    let dry = world.cell(wx, wy).unwrap();
    require(
        !Kind::AbyssShoal.suitable(dry),
        "wetland fixture did not start dry",
    )?;
    let r = journal.commit(
        &mut world,
        power(wx, wy, Power::RainHalo, BrushShape::Disk, 2),
    )?;
    require(
        matches!(r,Receipt::Power(x) if x.changed>0),
        "Rain Halo issued no wetland changes",
    )?;
    let wet = world.cell(wx, wy).unwrap();
    require(
        wet.water_mu > dry.water_mu && Kind::AbyssShoal.suitable(wet),
        "Rain Halo did not produce real aquatic habitat",
    )?;
    let receipt = journal.commit(
        &mut world,
        Command::Spawn {
            x: wx,
            y: wy,
            kind: Kind::AbyssShoal,
        },
    )?;
    let Receipt::Spawn(shoal) = receipt else {
        return Err("missing wetland shoal receipt".into());
    };
    let before = world
        .bestiary()
        .get(shoal)
        .ok_or("shoal missing")?
        .organism()
        .clone();
    let glow = if before.bioluminescence > 0.45 {
        125
    } else {
        875
    };
    require(
        journal.commit(
            &mut world,
            Command::Trait {
                id: shoal,
                slot: 1,
                value_permille: glow,
            },
        )? == Receipt::Trait,
        "trait edit did not commit",
    )?;
    let after = world
        .bestiary()
        .get(shoal)
        .ok_or("edited shoal missing")?
        .organism();
    let glow_before = before.bioluminescence;
    let glow_after = after.bioluminescence;
    require(
        (glow_before - glow_after).abs() > 0.05
            && (before.iridescence - after.iridescence).abs() < 1e-6
            && before.blueprint.genome.lineage_id == after.blueprint.genome.lineage_id,
        "glow edit changed the wrong trait or lineage",
    )?;

    let mut audio = Vec::new();
    audio_events(&mut world, 0, &mut audio);
    let mut oracle = Observatory::new();
    let mut economics = Vec::<Event>::new();
    let mut ages = Vec::new();
    for t in 0..TICKS {
        let planned = match t {
            0 => Some(Age::Veilrain),
            35 => Some(Age::Frostveil),
            75 => Some(Age::Amberwane),
            _ => None,
        };
        if let Some(age) = planned {
            require(
                journal.commit(&mut world, Command::Age(age))? == Receipt::Age(true)
                    && world.age() == age,
                "age did not change in the authoritative world",
            )?;
            ages.push((t, age));
        }
        // Restore local water while wetland is active; don't assert survival
        // later since the solver can move fauna and drain/freeze its habitat.
        if t == 24 {
            journal.commit(
                &mut world,
                power(wx, wy, Power::RainHalo, BrushShape::Ring, 1),
            )?;
            journal.commit(
                &mut world,
                Command::Terrain {
                    x: wx,
                    y: wy,
                    tool: Tool::Rain,
                },
            )?;
        }
        journal.advance(&mut world)?;
        oracle.record(&world, None); // Unmeasured, intentionally deterministic.
        let tick = world.tick();
        economics.extend(world.civilizations().events().filter(|e| {
            e.tick == tick && matches!(e.kind, EventKind::Trade | EventKind::War | EventKind::Truce)
        }));
        audio_events(&mut world, tick, &mut audio);
    }
    let save = journal.encode();
    let state = world.canonical_bytes()?;
    let (mut resumed_journal, mut resumed_world) = Journal::reopen(&save)?;
    require(
        resumed_journal.encode() == save && resumed_world.canonical_bytes()? == state,
        "cold reopen diverged in ABJ1 or complete canonical gameplay state",
    )?;
    let report = oracle.json(&world, REPORT_CAP)?;
    let csv = oracle.csv(REPORT_CAP)?;
    let mut summary=String::from("AETHERB0X controlled headless release rehearsal\nThis is a scripted fixture in an engine-generated world, not a balance or hardware benchmark.\n");
    use std::fmt::Write as _;
    writeln!(
        summary,
        "seed={SEED} preset={preset:?} side={SIDE} arena_ticks={TICKS}"
    )?;
    for (id, culture, (x, y)) in founding {
        writeln!(
            summary,
            "observed founding: id={id} culture={} site=({x},{y})",
            culture.name()
        )?;
    }
    for (tick, age) in ages {
        writeln!(summary, "confirmed age: tick={tick} {:?}", age)?;
    }
    writeln!(summary,"observed wetland restored via Rain Halo: tile=({wx},{wy}) water_mu {} -> {} shoal={shoal} present_at_reopen={}",
        dry.water_mu,wet.water_mu,resumed_world.bestiary().get(shoal).is_some())?;
    writeln!(summary,"observed live glow edit: individual={shoal} {glow_before:.4} -> {glow_after:.4}; sheen/lineage unchanged")?;
    for kind in [EventKind::Trade, EventKind::War, EventKind::Truce] {
        let count = economics.iter().filter(|v| v.kind == kind).count();
        writeln!(
            summary,
            "{kind:?}: {}",
            if count == 0 {
                "NOT OBSERVED".to_string()
            } else {
                format!("{count} chronicle receipts")
            }
        )?;
    }
    for receipt in economics.iter().take(48) {
        writeln!(
            summary,
            "internal receipt: tick={} {:?} towns={} / {} value={}",
            receipt.tick, receipt.kind, receipt.town, receipt.other, receipt.value
        )?;
    }
    journal.advance(&mut world)?;
    resumed_journal.advance(&mut resumed_world)?;
    require(
        journal.encode() == resumed_journal.encode()
            && world.canonical_bytes()? == resumed_world.canonical_bytes()?,
        "first continued tick after reopen diverged",
    )?;
    writeln!(
        summary,
        "cold reopen and first continuation: ABJ1 plus canonical state byte-for-byte identical"
    )?;
    let synthesised =
        (with_audio == Some(true)).then(|| soundscape::synthesize(SEED, &audio, &[], 4_000));
    if let Some(pcm) = &synthesised {
        require(
            pcm.iter().all(|x| x.is_finite() && x.abs() < 1.0)
                && pcm.iter().any(|x| x.abs() > 0.002),
            "invalid or silent audition",
        )?;
        writeln!(
            summary,
            "audio: {} accepted live cues, compressed offline audition only; no device playback",
            audio.len()
        )?;
    }

    fs::create_dir(&out)?;
    fs::write(out.join("rehearsal.abj1"), save)?;
    fs::write(out.join("canonical-state.abr"), state)?;
    fs::write(out.join("oracle.json"), report)?;
    fs::write(out.join("oracle.csv"), csv)?;
    fs::write(out.join("outcomes.txt"), &summary)?;
    if let Some(pcm) = synthesised {
        write_pcm16_wav(
            &out.join("original-offline-audition.wav"),
            &pcm,
            soundscape::SAMPLE_RATE,
        )?;
    }
    print!("{summary}");
    Ok(())
}
