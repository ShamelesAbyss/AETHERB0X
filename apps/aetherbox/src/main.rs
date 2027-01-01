#![forbid(unsafe_code)]

use aetherbox::{
    journal::{Brush, Command, Journal, Receipt},
    replay, trial_log,
    view::{build_frame, reference_png, Camera},
    Input, Preset, Tool, World,
};
use eidolith::entropy::EntropyMaterial as M;
use std::{
    error::Error,
    ffi::OsString,
    fs::{File, OpenOptions},
    io::{BufRead, Read, Write},
    path::Path,
};

const USAGE: &str = "usage: aetherbox <replay-output> [seed] [reference-map.png] [quads.abq1]\n       aetherbox script <preset> <side> <seed> <ticks> <input.txt> <replay-output> [reference-map.png] [quads.abq1]";
const MAX_SCRIPT: u64 = 1024 * 1024;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|v| v == "serve") {
        if args.len() > 3 {
            return Err("usage: aetherbox serve [seed] [preset]".into());
        }
        let seed = args
            .get(1)
            .map(|v| v.to_string_lossy().parse())
            .transpose()?
            .unwrap_or(4507);
        let preset = args
            .get(2)
            .map(parse_preset)
            .transpose()?
            .unwrap_or(Preset::Continents);
        return serve(
            seed,
            preset,
            std::io::stdin().lock(),
            std::io::stdout().lock(),
        );
    }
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
        Some("watershed") => Preset::Watershed,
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
    Ok(Input {
        tick: tick.parse()?,
        x: x.parse()?,
        y: y.parse()?,
        tool: parse_tool(name)?,
    })
}

fn parse_direction(s: &str) -> Result<aetherbox::powers::Direction, Box<dyn Error>> {
    use aetherbox::powers::Direction::*;
    Ok(match s {
        "n" => North,
        "e" => East,
        "s" => South,
        "w" => West,
        _ => return Err("invalid direction".into()),
    })
}

fn parse_tool(name: &str) -> Result<Tool, Box<dyn Error>> {
    Ok(match name {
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
        write_new(quads, &encode_frame(state, camera, pane))?;
    }
    println!(
        "seed={seed} side={} tick={} state_bytes={}",
        state.side(),
        state.tick(),
        bytes.len()
    );
    Ok(())
}

fn encode_frame(state: &World, camera: Camera, pane: [u16; 2]) -> Vec<u8> {
    let frame = build_frame(state.side(), camera, pane, |x, y| state.cell(x, y));
    packet_for(frame, pane)
}

fn packet_for(frame: Vec<eidolith::lumen_aion::LumenQuadInstance>, pane: [u16; 2]) -> Vec<u8> {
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
    data
}

fn serve(
    seed: u64,
    preset: Preset,
    mut source: impl BufRead,
    mut sink: impl Write,
) -> Result<(), Box<dyn Error>> {
    let mut state = World::new(seed, preset, 64)?;
    let mut journal = Journal::new(seed, preset, 64)?;
    let mut camera: Option<Camera> = None;
    let mut studio = None;
    let mut ui = aetherbox::presentation::WorldUi::default();
    let mut watch = aetherbox::observatory::Observatory::new();
    loop {
        let mut line = String::new();
        if source.by_ref().take(513).read_line(&mut line)? == 0 {
            break;
        }
        if line.len() > 512 || !line.ends_with('\n') {
            sink.write_all(b"ERR invalid command size or framing\n")?;
            sink.flush()?;
            break;
        }
        let fields: Vec<_> = line.split_ascii_whitespace().collect();
        if fields == ["QUIT"] {
            sink.write_all(b"OK\n")?;
            sink.flush()?;
            break;
        }
        let response = match fields.as_slice() {
            ["IMPORT_ETH1", w, h, x, y] => {
                let mut card = [0u8; 228];
                source.read_exact(&mut card)?;
                let result = (|| -> Result<u64, Box<dyn Error>> {
                    let p = pane(w, h)?;
                    let c = camera.unwrap_or_else(|| Camera::fit(state.side(), p));
                    let [x, y] = c.hit(state.side(), p, pair(x, y)?).ok_or("outside world")?;
                    let Receipt::Imported(id) =
                        journal.commit(&mut state, Command::Import { x, y, card })?
                    else {
                        return Err("invalid receipt".into());
                    };
                    Ok(id)
                })();
                match result {
                    Ok(id) => format!("OK imported={id}\n").into_bytes(),
                    Err(_) => b"ERR incompatible card or placement; world unchanged\n".to_vec(),
                }
            }
            ["LOAD", size] => {
                let size = size
                    .parse::<usize>()
                    .ok()
                    .filter(|&n| n <= aetherbox::journal::MAX_BYTES);
                let Some(size) = size else {
                    sink.write_all(b"ERR unsafe load size\n")?;
                    sink.flush()?;
                    break;
                };
                let mut bytes = vec![0; size];
                source.read_exact(&mut bytes)?;
                match Journal::reopen(&bytes) {
                    Ok((loaded, reconstructed)) => {
                        let regenerate_atlas = state.seed() != reconstructed.seed();
                        state = reconstructed;
                        journal = loaded;
                        camera = None;
                        ui = aetherbox::presentation::WorldUi::default();
                        watch = aetherbox::observatory::Observatory::new();
                        if regenerate_atlas {
                            studio = None;
                        }
                        b"OK\n".to_vec()
                    }
                    Err(_) => b"ERR invalid save; current world unchanged\n".to_vec(),
                }
            }
            _ => command(
                &mut state,
                &mut journal,
                &mut camera,
                &mut studio,
                &mut watch,
                &mut ui,
                &fields,
            )
            .unwrap_or_else(|_| b"ERR rejected command or inapplicable input\n".to_vec()),
        };
        sink.write_all(&response)?;
        sink.flush()?;
    }
    Ok(())
}

fn pane(w: &str, h: &str) -> Result<[u16; 2], Box<dyn Error>> {
    let v = [w.parse()?, h.parse()?];
    if !v.iter().all(|n| (1..=2048).contains(n)) {
        return Err("invalid viewport".into());
    }
    Ok(v)
}

fn pair(x: &str, y: &str) -> Result<[f32; 2], Box<dyn Error>> {
    let p: [f32; 2] = [x.parse()?, y.parse()?];
    if p.iter().any(|v| !v.is_finite() || v.abs() > 16_384.0) {
        return Err("invalid point".into());
    }
    Ok(p)
}

fn command(
    state: &mut World,
    journal: &mut Journal,
    camera: &mut Option<Camera>,
    studio: &mut Option<aetherbox::studio::StudioAtlas>,
    watch: &mut aetherbox::observatory::Observatory,
    ui: &mut aetherbox::presentation::WorldUi,
    args: &[&str],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let side = state.side();
    let with_camera = |camera: &mut Option<Camera>, p| {
        let mut c = camera.unwrap_or_else(|| Camera::fit(side, p));
        c.pan(side, p, [0.0; 2]);
        c
    };
    match args {
        [kind @ ("HARBOR_PACT" | "WILDSONG")] => {
            let (label, (prepared, world)) = if *kind == "HARBOR_PACT" {
                ("Harbor Pact", aetherbox::harbor_pact::prepare()?)
            } else {
                ("Wildsong", aetherbox::wildsong::prepare()?)
            };
            *state = world;
            *journal = prepared;
            *camera = None;
            *studio = None;
            *watch = aetherbox::observatory::Observatory::new();
            *ui = aetherbox::presentation::WorldUi::default();
            ui.set_paused(true);
            return Ok(format!("OK {label} · tick {} · paused\n", state.tick()).into_bytes());
        }
        ["ATLAS"] => {
            if studio.is_none() {
                *studio = Some(aetherbox::studio::StudioAtlas::bake(state.seed())?);
            }
            let image = &studio.as_ref().ok_or("atlas unavailable")?.image;
            let mut packet = b"ABA1".to_vec();
            for n in [image.width, image.height, image.data.len()] {
                packet.extend_from_slice(&(n as u32).to_le_bytes());
            }
            packet.extend_from_slice(&image.data);
            return Ok(packet);
        }
        ["STUDIO_FRAME", w, h] => {
            let p = pane(w, h)?;
            let c = with_camera(camera, p);
            *camera = Some(c);
            let studio = studio.as_ref().ok_or("request the atlas first")?;
            let frame = ui.frame_budgeted(state, studio, c, p);
            return Ok(packet_for(frame, p));
        }
        ["FRAME", w, h] => {
            let p = pane(w, h)?;
            let c = with_camera(camera, p);
            *camera = Some(c);
            return Ok(encode_frame(state, c, p));
        }
        ["FIT", w, h] => *camera = Some(Camera::fit(side, pane(w, h)?)),
        ["PAN", w, h, dx, dy] => {
            let p = pane(w, h)?;
            let mut c = with_camera(camera, p);
            c.pan(side, p, pair(dx, dy)?);
            *camera = Some(c);
        }
        ["ZOOM", w, h, x, y, factor] => {
            let p = pane(w, h)?;
            let factor: f32 = factor.parse()?;
            if !factor.is_finite() || !(0.25..=4.0).contains(&factor) {
                return Err("invalid factor".into());
            }
            let mut c = with_camera(camera, p);
            c.zoom_at(side, p, pair(x, y)?, factor);
            *camera = Some(c);
        }
        ["POWER", w, h, x, y, power] => {
            let p = pane(w, h)?;
            let [x, y] = with_camera(camera, p)
                .hit(side, p, pair(x, y)?)
                .ok_or("outside world")?;
            if let Ok(tool) = parse_tool(power) {
                journal.commit(state, Command::Terrain { x, y, tool })?;
            } else {
                let power = parse_power(power)?;
                let Receipt::Power(p) = journal.commit(
                    state,
                    Command::Power {
                        x,
                        y,
                        power,
                        direction: aetherbox::powers::Direction::East,
                        brush: None,
                    },
                )?
                else {
                    return Err("invalid receipt".into());
                };
                return Ok(format!("OK changed={} blocked={}\n", p.changed, p.blocked).into_bytes());
            }
        }
        ["FORTIFY", town] => {
            journal.commit(state, Command::Fortify(town.parse()?))?;
        }
        ["PLANT_CROP", town, x, y] => {
            let r = journal.commit(
                state,
                Command::PlantCrop {
                    town: town.parse()?,
                    x: x.parse()?,
                    y: y.parse()?,
                },
            )?;
            return Ok(format!("OK {r:?}\n").into_bytes());
        }
        ["HARVEST_CROP", id] => {
            let r = journal.commit(state, Command::HarvestCrop(id.parse()?))?;
            return Ok(format!("OK {r:?}\n").into_bytes());
        }
        ["SETTLE", culture, x, y] => {
            use aetherbox::civilizations::Culture;
            let culture = match *culture {
                "human" => Culture::Dawnfolk,
                "dwarf" => Culture::Stonekin,
                "elf" => Culture::Verdant,
                "orc" => Culture::Emberborn,
                _ => return Err("invalid culture".into()),
            };
            let result = journal.commit(
                state,
                Command::SendSettlers {
                    x: x.parse()?,
                    y: y.parse()?,
                    culture,
                },
            )?;
            return Ok(format!("OK {result:?}\n").into_bytes());
        }
        ["CANCEL_SETTLERS", id] => {
            journal.commit(state, Command::CancelSettlers { id: id.parse()? })?;
        }
        ["FOUND", w, h, x, y, culture] => {
            use aetherbox::civilizations::Culture;
            let p = pane(w, h)?;
            let [x, y] = with_camera(camera, p)
                .hit(side, p, pair(x, y)?)
                .ok_or("outside world")?;
            let culture = match *culture {
                "human" => Culture::Dawnfolk,
                "dwarf" => Culture::Stonekin,
                "elf" => Culture::Verdant,
                "orc" => Culture::Emberborn,
                _ => return Err("unknown culture".into()),
            };
            let Receipt::Found(id) = journal.commit(state, Command::Found { x, y, culture })?
            else {
                return Err("invalid receipt".into());
            };
            return Ok(format!("OK town={id}\n").into_bytes());
        }
        ["SPAWN", w, h, x, y, kind] | ["BREED", w, h, x, y, kind] => {
            let p = pane(w, h)?;
            let [x, y] = with_camera(camera, p)
                .hit(side, p, pair(x, y)?)
                .ok_or("outside world")?;
            let id = if args[0] == "SPAWN" {
                let kind = aetherbox::bestiary::Kind::from_byte(kind.parse()?)
                    .ok_or("unknown creature")?;
                let Receipt::Spawn(id) = journal.commit(state, Command::Spawn { x, y, kind })?
                else {
                    return Err("invalid receipt".into());
                };
                id
            } else {
                let (a, b) = kind.split_once(',').ok_or("expected both parent IDs")?;
                let Receipt::Breed(id) = journal.commit(
                    state,
                    Command::Breed {
                        x,
                        y,
                        parent_a: a.parse()?,
                        parent_b: b.parse()?,
                    },
                )?
                else {
                    return Err("invalid receipt".into());
                };
                id
            };
            return Ok(format!("OK creature={id}\n").into_bytes());
        }
        ["AGE", name] => {
            let age = aetherbox::powers::Age::ALL
                .into_iter()
                .find(|age| age.name().eq_ignore_ascii_case(name))
                .ok_or("unknown age")?;
            journal.commit(state, Command::Age(age))?;
        }
        ["SOUND", duration] | ["AMBIENCE", duration] => {
            let duration: u32 = duration.parse()?;
            if !(40..=1000).contains(&duration) {
                return Err("invalid audio duration".into());
            }
            let (events, choir) = if args[0] == "SOUND" {
                (state.take_sound_events(), Vec::new())
            } else {
                (Vec::new(), live_choir(state))
            };
            let data = if events.is_empty() && choir.is_empty() {
                Vec::new()
            } else {
                aetherbox::soundscape::synthesize(state.seed(), &events, &choir, duration)
            };
            let mut packet = b"ABS1".to_vec();
            for n in [48_000u32, 2, data.len() as u32] {
                packet.extend_from_slice(&n.to_le_bytes());
            }
            for f in data {
                packet.extend_from_slice(&f.to_le_bytes());
            }
            return Ok(packet);
        }
        ["HUD", w, h, x, y] => {
            use aetherbox::presentation::Tap;
            let p = pane(w, h)?;
            let c = with_camera(camera, p);
            let outcome = ui.tap(state, journal, c, p, pair(x, y)?)?;
            return match outcome {
                Tap::Paused(paused) => Ok(format!("OK paused={}\n", u8::from(paused)).into_bytes()),
                Tap::Inspected(x, y) => inspect_tile(state, x, y),
                Tap::Stepped => {
                    watch.record(state, None);
                    Ok(b"OK stepped\n".to_vec())
                }
                Tap::ReplayCapped => Ok(
                    b"ERR safe replay ceiling reached; inspect and export still available\n"
                        .to_vec(),
                ),
                Tap::Outside => Ok(b"ERR outside world\n".to_vec()),
                _ => Ok(b"OK\n".to_vec()),
            };
        }
        ["PLAY", running] => ui.set_paused(match *running {
            "0" => true,
            "1" => false,
            _ => return Err("invalid running flag".into()),
        }),
        ["MAP", layer] => {
            use aetherbox::political::PoliticalLayer as L;
            ui.set_layer(match *layer {
                "off" => L::Off,
                "claims" => L::Claims,
                "relations" => L::Diplomacy,
                "combined" => L::Combined,
                _ => return Err("unknown political layer".into()),
            });
        }
        ["INSPECT", w, h, x, y] => {
            let p = pane(w, h)?;
            let [x, y] = with_camera(camera, p)
                .hit(side, p, pair(x, y)?)
                .ok_or("outside world")?;
            return inspect_tile(state, x, y);
        }
        ["STEP"] => step_with_oracle(state, journal, watch)?,
        ["STEP", n] => {
            let n: u8 = n.parse()?;
            if n > 32 {
                return Err("tick budget exceeded".into());
            }
            for _ in 0..n {
                step_with_oracle(state, journal, watch)?;
            }
        }
        ["STARFALL_SCATTER", x, y, shape, radius, intensity] => {
            use aetherbox::{
                journal::Brush,
                powers::{BrushShape, Intensity},
            };
            let brush = Brush {
                shape: match *shape {
                    "point" => BrushShape::Point,
                    "disk" => BrushShape::Disk,
                    "ring" => BrushShape::Ring,
                    "scatter" => BrushShape::Scatter,
                    _ => return Err("invalid shape".into()),
                },
                radius: radius.parse()?,
                intensity: match *intensity {
                    "gentle" => Intensity::Gentle,
                    "steady" => Intensity::Steady,
                    "grand" => Intensity::Grand,
                    _ => return Err("invalid intensity".into()),
                },
            };
            let report = journal.commit(
                state,
                Command::StarfallScatter {
                    x: x.parse()?,
                    y: y.parse()?,
                    brush,
                },
            )?;
            return Ok(format!("OK {report:?}\n").into_bytes());
        }
        ["CAST", w, h, x, y, name, direction, shape, radius, intensity] => {
            use aetherbox::powers::{BrushShape, Intensity};
            let p = pane(w, h)?;
            let [x, y] = with_camera(camera, p)
                .hit(side, p, pair(x, y)?)
                .ok_or("outside world")?;
            let direction = parse_direction(direction)?;
            let shape = match *shape {
                "point" => BrushShape::Point,
                "disk" => BrushShape::Disk,
                "ring" => BrushShape::Ring,
                "scatter" => BrushShape::Scatter,
                _ => return Err("invalid shape".into()),
            };
            let intensity = match *intensity {
                "gentle" => Intensity::Gentle,
                "steady" => Intensity::Steady,
                "grand" => Intensity::Grand,
                _ => return Err("invalid intensity".into()),
            };
            let radius = radius.parse()?;
            let Receipt::Power(receipt) = journal.commit(
                state,
                Command::Power {
                    x,
                    y,
                    power: parse_power(name)?,
                    direction,
                    brush: Some(Brush {
                        shape,
                        radius,
                        intensity,
                    }),
                },
            )?
            else {
                return Err("invalid receipt".into());
            };
            return Ok(format!(
                "OK changed={} blocked={}\n",
                receipt.changed, receipt.blocked
            )
            .into_bytes());
        }
        ["TORNADO", x, y, direction, spin, radius, steps] => {
            let spec = aetherbox::tornadoes::StormSpec {
                center: (x.parse()?, y.parse()?),
                direction: parse_direction(direction)?,
                spin: match *spin {
                    "cw" => aetherbox::gales::Spin::Clockwise,
                    "ccw" => aetherbox::gales::Spin::CounterClockwise,
                    _ => return Err("invalid tornado spin".into()),
                },
                radius: radius.parse()?,
                steps: steps.parse()?,
            };
            let result = journal.commit(state, Command::Tornado(spec))?;
            return Ok(format!("OK {result:?}\n").into_bytes());
        }
        ["FOOTBRIDGE", town, x, y, axis] => {
            use aetherbox::footbridges::{BridgeAxis, BridgeSpec};
            let axis = match *axis {
                "ew" => BridgeAxis::EastWest,
                "ns" => BridgeAxis::NorthSouth,
                _ => return Err("invalid crossing axis".into()),
            };
            let report = journal.commit(
                state,
                Command::BuildFootbridge(BridgeSpec {
                    town: town.parse()?,
                    wet: (x.parse()?, y.parse()?),
                    axis,
                }),
            )?;
            return Ok(format!("OK {report:?}\n").into_bytes());
        }
        ["BRIDGE_CARAVAN", origin, destination, bridge] => {
            let report = journal.commit(
                state,
                Command::BridgeCaravan {
                    origin: origin.parse()?,
                    destination: destination.parse()?,
                    bridge: bridge.parse()?,
                },
            )?;
            return Ok(format!("OK {report:?}\n").into_bytes());
        }
        ["ROAD_LOG"] => {
            let mut out = String::from("OK from_x,from_y,to_x,to_y,passes,last_tick\n");
            if let Some(paths) = state.road_trails() {
                use std::fmt::Write as _;
                for e in paths.edges() {
                    writeln!(
                        out,
                        "{},{},{},{},{},{}",
                        e.from.0, e.from.1, e.to.0, e.to.1, e.passes, e.last_tick
                    )?;
                }
            }
            return Ok(out.into_bytes());
        }
        ["TORNADO_LOG"] => {
            let mut out = String::from(
                "OK tick,id,x,y,moved,stopped,damaged_tiles,vegetation_lost,fuel_lost,end\n",
            );
            for r in state.tornado_receipts() {
                use std::fmt::Write as _;
                writeln!(
                    out,
                    "{},{},{},{},{},{},{},{},{},{:?}",
                    r.tick,
                    r.pulse.id,
                    r.pulse.center.0,
                    r.pulse.center.1,
                    r.impact.moved,
                    r.impact.stopped,
                    r.impact.damaged_cells,
                    r.impact.vegetation_lost,
                    r.impact.fuel_lost,
                    r.pulse.end
                )?;
            }
            return Ok(out.into_bytes());
        }
        ["SKYFRONT", kind, x, y, direction, width, steps] => {
            let spec = aetherbox::skyfronts::FrontSpec {
                kind: match *kind {
                    "rain" => aetherbox::skyfronts::FrontKind::Rain,
                    "snow" => aetherbox::skyfronts::FrontKind::Snow,
                    _ => return Err("invalid skyfront".into()),
                },
                x: x.parse()?,
                y: y.parse()?,
                direction: parse_direction(direction)?,
                half_width: width.parse()?,
                steps: steps.parse()?,
            };
            let result = journal.commit(state, Command::Skyfront(spec))?;
            return Ok(format!("OK {result:?}\n").into_bytes());
        }
        ["TIDE", x, y, direction, width, reach] => {
            let spec = aetherbox::tide_call::TideSpec {
                x: x.parse()?,
                y: y.parse()?,
                direction: parse_direction(direction)?,
                half_width: width.parse()?,
                reach: reach.parse()?,
                intensity: aetherbox::powers::Intensity::Steady,
            };
            let r = journal.commit(state, Command::Tide(spec))?;
            return Ok(format!("OK {r:?}\n").into_bytes());
        }
        ["MIRE", x, y] => {
            let receipt = journal.commit(
                state,
                Command::Aethermire {
                    x: x.parse()?,
                    y: y.parse()?,
                },
            )?;
            return Ok(format!("OK {receipt:?}\n").into_bytes());
        }
        [kind @ ("SHEPHERD" | "CHANCE"), x, y] => {
            let x = x.parse()?;
            let y = y.parse()?;
            let command = if *kind == "SHEPHERD" {
                Command::ShepherdPull { x, y }
            } else {
                Command::RuneOfChance { x, y }
            };
            let receipt = journal.commit(state, command)?;
            return Ok(format!("OK {receipt:?}\n").into_bytes());
        }
        ["CARAVAN", origin, destination] => {
            let receipt = journal.commit(
                state,
                Command::LandCaravan {
                    origin: origin.parse()?,
                    destination: destination.parse()?,
                },
            )?;
            return Ok(format!("OK {receipt:?}\n").into_bytes());
        }
        ["CANCEL_CARAVAN", id] => {
            let receipt = journal.commit(state, Command::CancelLandCaravan(id.parse()?))?;
            return Ok(format!("OK {receipt:?}\n").into_bytes());
        }
        ["SUPPLY", origin, destination] => {
            journal.commit(
                state,
                Command::Supply {
                    origin: origin.parse()?,
                    destination: destination.parse()?,
                },
            )?;
        }
        ["RAID", origin, destination] => {
            journal.commit(
                state,
                Command::Raid {
                    origin: origin.parse()?,
                    destination: destination.parse()?,
                },
            )?;
        }
        ["VOYAGE_PREVIEW", origin, destination, purpose] => {
            use aetherbox::civilizations::VoyagePurpose;
            let purpose = match *purpose {
                "migration" => VoyagePurpose::Migration,
                "raid" => VoyagePurpose::Raid,
                "supply" => VoyagePurpose::Supply,
                "siege" => VoyagePurpose::Siege,
                _ => return Err("unknown voyage purpose".into()),
            };
            let preview = state.voyage_preview(origin.parse()?, destination.parse()?, purpose);
            return Ok(format!("OK {preview:?}\n").into_bytes());
        }
        ["VOYAGE", origin, destination] => {
            journal.commit(
                state,
                Command::Voyage {
                    origin: origin.parse()?,
                    destination: destination.parse()?,
                },
            )?;
        }
        ["DECREE", a, b, kind] => {
            use aetherbox::civilizations::Decree;
            let kind = match *kind {
                "truce" => Decree::Truce,
                "alliance" => Decree::Alliance,
                "dissolve" => Decree::Dissolve,
                _ => return Err("unknown decree".into()),
            };
            journal.commit(
                state,
                Command::Decree {
                    a: a.parse()?,
                    b: b.parse()?,
                    kind,
                },
            )?;
        }
        ["CALAMITY", w, h, x, y, name] | ["WARD", w, h, x, y, name] => {
            use aetherbox::calamities::CalamityKind as C;
            let p = pane(w, h)?;
            let [x, y] = with_camera(camera, p)
                .hit(side, p, pair(x, y)?)
                .ok_or("outside world")?;
            if args[0] == "WARD" {
                let Receipt::Warded(hit) = journal.commit(
                    state,
                    Command::Ward {
                        id: name.parse()?,
                        x,
                        y,
                    },
                )?
                else {
                    return Err("invalid receipt".into());
                };
                return Ok(format!("OK damage_tenths={hit}\n").into_bytes());
            }
            let kind = match *name {
                "cindercoil" => C::Cindercoil,
                "flintskitter" => C::Flintskitter,
                _ => return Err("unknown calamity".into()),
            };
            let Receipt::Summoned(id) = journal.commit(state, Command::Summon { kind, x, y })?
            else {
                return Err("invalid receipt".into());
            };
            return Ok(format!("OK calamity={id}\n").into_bytes());
        }
        ["AFFLICT", id, effect] => {
            let effect = aetherbox::bestiary::AfflictionEffect::from_byte(effect.parse()?)
                .ok_or("unknown affliction")?;
            journal.commit(
                state,
                Command::Affliction {
                    id: id.parse()?,
                    effect,
                },
            )?;
        }
        ["DRIVE", id, dx, dy] => {
            journal.commit(
                state,
                Command::DriveCalamity {
                    id: id.parse()?,
                    dx: dx.parse()?,
                    dy: dy.parse()?,
                },
            )?;
        }
        ["RELEASE", id] => {
            journal.commit(state, Command::ReleaseCalamity { id: id.parse()? })?;
        }
        ["POPULATE", count] => {
            let Receipt::Populated(admitted) = journal.commit(
                state,
                Command::Populate {
                    requested: count.parse()?,
                },
            )?
            else {
                return Err("invalid receipt".into());
            };
            return Ok(format!("OK admitted={admitted}\n").into_bytes());
        }
        ["LOD", rx, ry, tier] => {
            use aetherbox::population::Lod;
            let lod = match *tier {
                "0" => Lod::Dormant,
                "1" => Lod::Broad,
                "2" => Lod::Local,
                "3" => Lod::Detail,
                _ => return Err("invalid tier".into()),
            };
            journal.commit(
                state,
                Command::PopulationLod {
                    rx: rx.parse()?,
                    ry: ry.parse()?,
                    lod,
                },
            )?;
        }
        ["POPULATION"] => {
            let count = state.population().map_or(0, |p| p.len());
            let report = state.population_report();
            return Ok(format!(
                "OK alive={count} advanced={} moved={} probes={}\n",
                report.advanced, report.moved, report.probed
            )
            .into_bytes());
        }
        ["EXOTIC", w, h, x, y, recipe] => {
            let p = pane(w, h)?;
            let [x, y] = with_camera(camera, p)
                .hit(side, p, pair(x, y)?)
                .ok_or("outside world")?;
            let recipe =
                aetherbox::exotics::Recipe::from_byte(recipe.parse()?).ok_or("unknown exotic")?;
            let Receipt::ExoticSpawned(id) =
                journal.commit(state, Command::SpawnExotic { recipe, x, y })?
            else {
                return Err("invalid receipt".into());
            };
            return Ok(format!("OK exotic={id}\n").into_bytes());
        }
        ["RUNES", w, h, x, y, size, rule, stamp] => {
            use aetherbox::runic_patterns::{Rule, Stamp};
            let p = pane(w, h)?;
            let origin = with_camera(camera, p)
                .hit(side, p, pair(x, y)?)
                .ok_or("outside world")?;
            let size = size.parse()?;
            let rule = match *rule {
                "life" => Rule::Life,
                "parity" => Rule::Parity,
                _ => return Err("unknown rule".into()),
            };
            let stamp = match *stamp {
                "blinker" => Stamp::Blinker,
                "block" => Stamp::Block,
                "cross" => Stamp::Cross,
                _ => return Err("unknown stamp".into()),
            };
            let Receipt::RunesSeeded(n) = journal.commit(
                state,
                Command::SeedRunes {
                    origin,
                    size: [size; 2],
                    rule,
                    stamp,
                },
            )?
            else {
                return Err("invalid receipt".into());
            };
            return Ok(format!("OK seeded={n}\n").into_bytes());
        }
        ["BIOME", w, h, x, y, id] => {
            let p = pane(w, h)?;
            let [x, y] = with_camera(camera, p)
                .hit(side, p, pair(x, y)?)
                .ok_or("outside world")?;
            let profile =
                aetherbox::biome_brush::Profile::from_wire(id.parse()?).ok_or("unknown biome")?;
            let Receipt::Biome(changed) =
                journal.commit(state, Command::Biome { x, y, profile })?
            else {
                return Err("invalid receipt".into());
            };
            return Ok(format!("OK biome={} changed={changed}\n", profile.label()).into_bytes());
        }
        ["CLEAR_RUNES"] => {
            journal.commit(state, Command::ClearRunes)?;
        }
        ["GALE", w, h, x, y, radius, spin] => {
            let p = pane(w, h)?;
            let [x, y] = with_camera(camera, p)
                .hit(side, p, pair(x, y)?)
                .ok_or("outside world")?;
            let spin = match *spin {
                "cw" => aetherbox::gales::Spin::Clockwise,
                "ccw" => aetherbox::gales::Spin::CounterClockwise,
                _ => return Err("unknown spin".into()),
            };
            let Receipt::Gale(report) = journal.commit(
                state,
                Command::Gale {
                    x,
                    y,
                    radius: radius.parse()?,
                    spin,
                },
            )?
            else {
                return Err("invalid receipt".into());
            };
            return Ok(format!(
                "OK moved={} engine_contacts={} stopped={}\n",
                report.moved, report.swept_contacts, report.stopped
            )
            .into_bytes());
        }
        ["GEOLOGY", x, y] => {
            let sample = state
                .geology()
                .and_then(|g| g.sample(state.side(), x.parse().ok()?, y.parse().ok()?))
                .ok_or("no projected core")?;
            return Ok(format!("OK projected core {:?} region={} strata={:?} moisture={} heat={} fault={} deposit={:?}\n",
                sample.core_xy,sample.region,sample.strata,sample.moisture,sample.heat,sample.fault_offset,sample.deposit.map(|d|d.form)).into_bytes());
        }
        ["RELOCATE", id, w, h, x, y] | ["UPLIFT", id, w, h, x, y] => {
            let p = pane(w, h)?;
            let [x, y] = with_camera(camera, p)
                .hit(side, p, pair(x, y)?)
                .ok_or("outside world")?;
            let id = id.parse()?;
            if args[0] == "UPLIFT" {
                let Receipt::Chartered(town) =
                    journal.commit(state, Command::Uplift { id, x, y })?
                else {
                    return Err("invalid receipt".into());
                };
                return Ok(format!("OK chartered town={town}\n").into_bytes());
            }
            journal.commit(state, Command::Relocate { id, x, y })?;
        }
        ["TRAIT", id, slot, permille] => {
            journal.commit(
                state,
                Command::Trait {
                    id: id.parse()?,
                    slot: slot.parse()?,
                    value_permille: permille.parse()?,
                },
            )?;
        }
        ["TRAITS", id] => {
            let organism = state
                .bestiary()
                .get(id.parse()?)
                .ok_or("creature not found")?
                .organism();
            let parts: Vec<_> = aetherbox::trait_book::TraitSlot::ALL
                .iter()
                .map(|s| format!("{}={:.3}", s.spec().label, s.expressed_value(organism)))
                .collect();
            return Ok(format!("OK {}\n", parts.join(" | ")).into_bytes());
        }
        ["SAVE"] => {
            let bytes = journal.encode();
            let mut head = b"ABSV".to_vec();
            head.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            head.extend_from_slice(&bytes);
            return Ok(head);
        }
        ["FIELD_FRAME", w, h] => {
            let p = pane(w, h)?;
            let c = camera.unwrap_or_else(|| Camera::fit(state.side(), p));
            if studio.is_none() {
                *studio = Some(aetherbox::studio::StudioAtlas::bake(state.seed())?);
            }
            let frame = aetherbox::presentation::scene_page_frame(
                state,
                studio.as_ref().ok_or("atlas unavailable")?,
                aetherbox::specimen_gallery::page()?,
                c,
                p,
            );
            return Ok(packet_for(frame, p));
        }
        ["SPECIES_PAGE"] => {
            let image = &aetherbox::specimen_gallery::page()?.image;
            let mut packet = b"ABA1".to_vec();
            for value in [image.width, image.height, image.data.len()] {
                packet.extend_from_slice(&(value as u32).to_le_bytes());
            }
            packet.extend_from_slice(&image.data);
            return Ok(packet);
        }
        ["SPECIES_PROOF", w, h, phase] => {
            let pane = pane(w, h)?;
            let pose = *aetherbox::studio_species_page::SpeciesPose::ALL
                .get(phase.parse::<usize>()?)
                .ok_or("invalid species pose")?;
            let frame = aetherbox::specimen_gallery::frame(
                aetherbox::specimen_gallery::page()?,
                pane,
                pose,
            );
            return Ok(packet_for(frame, pane));
        }
        ["FIELD", x, y, kingdom, plan, stage, design] => {
            let entry = aetherbox::specimen_studio::CatalogEntry::from_codes(
                kingdom.parse()?,
                plan.parse()?,
            )
            .ok_or("not an engine-preferred pairing")?;
            let stage =
                eidolith_ethelia::blueprint::DevelopmentalStage::try_from_u8(stage.parse()?)
                    .ok_or("unknown stage")?;
            let result = journal.commit(
                state,
                Command::DeploySpecimen {
                    x: x.parse()?,
                    y: y.parse()?,
                    entry,
                    stage,
                    design: design.parse()?,
                },
            )?;
            return Ok(format!("OK {result:?}\n").into_bytes());
        }
        ["FIELD_CARD", id] => {
            let id = id.parse()?;
            let actor = state
                .field()
                .and_then(|r| r.get(id))
                .ok_or("no such field specimen")?;
            return Ok(file_packet(b"ABEC", actor.card()));
        }
        ["FIELD_PNG", id, size] => {
            let id = id.parse()?;
            let actor = state
                .field()
                .and_then(|r| r.get(id))
                .ok_or("no such field specimen")?;
            return Ok(file_packet(
                b"ABPN",
                &aetherbox::snapshots::organism_png(actor.organism(), size.parse()?)?,
            ));
        }
        ["BESTIARY_CATALOG"] => {
            use std::fmt::Write;
            let mut index = String::from("kingdom_id,plan_id,kingdom,plan,status\n");
            for entry in aetherbox::specimen_studio::catalogue() {
                writeln!(
                    &mut index,
                    "{},{},{:?},{:?},card-only",
                    entry.kingdom as u8, entry.plan as u8, entry.kingdom, entry.plan
                )?;
            }
            return Ok(file_packet(b"ABBC", index.as_bytes()));
        }
        [op @ ("AUTHOR_ETH1" | "AUTHOR_PNG"), kingdom, plan, stage, design, rest @ ..] => {
            use aetherbox::specimen_studio::{author, CatalogEntry};
            use eidolith_ethelia::blueprint::DevelopmentalStage;
            let stage = DevelopmentalStage::try_from_u8(stage.parse()?).ok_or("unknown stage")?;
            let entry = CatalogEntry::from_codes(kingdom.parse()?, plan.parse()?)
                .ok_or("not an engine-preferred pairing")?;
            let specimen = author(state.seed(), design.parse()?, entry, stage)?;
            return match (*op, rest) {
                ("AUTHOR_ETH1", []) => Ok(file_packet(b"ABEC", &specimen.card.export_eth1())),
                ("AUTHOR_PNG", [size]) => Ok(file_packet(
                    b"ABPN",
                    &aetherbox::snapshots::organism_png(&specimen.organism, size.parse()?)?,
                )),
                _ => Err("invalid authoring command".into()),
            };
        }
        ["CARD", id] => {
            let unit = state
                .bestiary()
                .get(id.parse()?)
                .ok_or("no such creature")?;
            let card =
                aetherbox::trait_cards::TraitCard::from_blueprint(&unit.organism().blueprint)?;
            let mut packet = b"ABCT".to_vec();
            packet.extend_from_slice(&card.export_eth1());
            return Ok(packet);
        }
        ["MAP_PNG", size] => {
            if studio.is_none() {
                *studio = Some(aetherbox::studio::StudioAtlas::bake(state.seed())?);
            }
            let image = aetherbox::snapshots::map_png(
                state,
                studio.as_ref().ok_or("atlas unavailable")?,
                size.parse()?,
            )?;
            return Ok(file_packet(b"ABPN", &image));
        }
        ["EXOTIC_PNG", id, size] => {
            let id: u32 = id.parse()?;
            let actor = state
                .exotics()
                .and_then(|registry| registry.individuals().find(|a| a.id == id))
                .ok_or("no such exotic")?;
            let image = aetherbox::snapshots::organism_png(actor.organism(), size.parse()?)?;
            return Ok(file_packet(b"ABPN", &image));
        }
        ["PORTRAIT_PNG", id, size] => {
            let image = aetherbox::snapshots::creature_png(state, id.parse()?, size.parse()?)?;
            return Ok(file_packet(b"ABPN", &image));
        }
        ["AUTO_AGES", value] => {
            let enabled = match *value {
                "on" => true,
                "off" => false,
                _ => return Err("expected on or off".into()),
            };
            journal.commit(state, Command::AgeCycle(enabled))?;
        }
        ["AGE_STATUS"] => {
            return Ok(format!(
                "OK age={} next={:?} tick={}\n",
                state.age().name(),
                state.age_cycle(),
                state.tick()
            )
            .into_bytes());
        }
        ["HISTORY_CSV"] => {
            return Ok(file_packet(
                b"ABCV",
                aetherbox::observatory::chronicle_csv(state, 262_144)?.as_bytes(),
            ))
        }
        ["ORACLE_CSV"] => return Ok(file_packet(b"ABCV", watch.csv(262_144)?.as_bytes())),
        ["ORACLE"] => return Ok(format!("OK {}\n", watch.json(state, 262_144)?).into_bytes()),
        ["STATUS"] => {
            return Ok(format!(
                "OK tick={} side={} replay_ticks_left={}\n",
                state.tick(),
                side,
                journal.replay_ticks_remaining()
            )
            .into_bytes())
        }
        _ => return Err("unknown command".into()),
    }
    Ok(b"OK\n".to_vec())
}

fn file_packet(magic: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(magic);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

fn inspect_tile(state: &World, x: u16, y: u16) -> Result<Vec<u8>, Box<dyn Error>> {
    if let Some(party) = state
        .settlers()
        .and_then(|s| s.parties().iter().find(|p| p.tile() == (x, y)))
    {
        return Ok(format!(
            "OK charter #{} {} path_steps={} issued={}\n",
            party.id(),
            party.culture().name(),
            party.path().len() - 1,
            party.issued_tick()
        )
        .into_bytes());
    }
    let c = state.cell(x, y).ok_or("outside world")?;
    if let Some(actor) = state
        .field()
        .and_then(|field| field.individuals().find(|a| a.tile() == (x, y)))
    {
        let org = actor.organism();
        return Ok(format!(
            "OK field #{} {:?} {:?} HP={} age={} motion={:?} stage={:?}\n",
            actor.id(),
            actor.entry().kingdom,
            actor.entry().plan,
            actor.health(),
            actor.age_ticks(),
            actor.motion(),
            org.blueprint.stage
        )
        .into_bytes());
    }
    if let Some(a) = state
        .exotics()
        .and_then(|r| r.individuals().find(|a| a.x == x && a.y == y))
    {
        return Ok(format!(
            "OK {} #{} HP={} energy={} age={} plan={:?} gait={:?}\n",
            a.recipe.label(),
            a.id,
            a.health,
            a.energy,
            a.age_ticks,
            a.organism().blueprint.plan,
            a.organism().locomotion
        )
        .into_bytes());
    }
    if let Some(p) = state.population() {
        if let Some(actor) = p
            .region_actors((x / 16) as u8, (y / 16) as u8)
            .and_then(|mut rows| rows.find(|a| a.x == x && a.y == y))
        {
            return Ok(format!(
                "OK Colony {} #{} health={} energy={} age={}\n",
                actor.kind.label(),
                actor.id,
                actor.health,
                actor.energy,
                actor.age_ticks
            )
            .into_bytes());
        }
    }
    if let Some(unit) = state
        .bestiary()
        .individuals()
        .find(|u| u.x == x && u.y == y)
    {
        let o = unit.organism();
        return Ok(format!(
            "OK {} #{} health={} energy={} age={} diet={:?} legs={} glow={:.2}\n",
            unit.kind.label(),
            unit.id,
            unit.health,
            unit.energy,
            unit.age_ticks,
            o.diet,
            o.leg_count,
            o.bioluminescence
        )
        .into_bytes());
    }
    let civ = state.civilizations();
    if let Some(town) = civ.towns().iter().find(|t| t.x == x && t.y == y) {
        return Ok(format!(
            "OK {:?} #{} residents={} houses={} food={} wood={} stone={} scarcity={} workshop={} leader={} fortified={}\n",
            town.culture,
            town.id,
            town.residents,
            town.houses,
            town.food,
            town.wood,
            town.stone,
            town.hungry_ticks,
            state.industry().tier(town.id).title(town.culture),
            civ.leader(town.id).map_or_else(|| "none".to_owned(), |leader| format!("#{} since {}",leader.worker_id,leader.since_tick)),
            civ.is_fortified(town.id),
        )
        .into_bytes());
    }
    if let Some(worker) = civ.workers().iter().find(|a| a.x == x && a.y == y) {
        let brain = civ.neural_snapshot(worker.id);
        let latest = civ.environment_memories(worker.id).last().map_or_else(
            || "none".to_owned(),
            |event| {
                format!(
                    "{}@{},{} tick={}",
                    event.kind.label(),
                    event.x,
                    event.y,
                    event.tick
                )
            },
        );
        return Ok(format!(
            "OK Worker #{} town={} HP={} actual={:?} intent={:?} memories={} latest={latest}\n",
            worker.id,
            worker.town,
            worker.hp,
            worker.job,
            brain.as_ref().and_then(|b| b.proposed_action),
            brain.map_or(0, |b| b.memory_total_records)
        )
        .into_bytes());
    }
    if let Some(plot) = state
        .crops()
        .and_then(|r| r.plots().iter().find(|p| p.tile() == (x, y)))
    {
        return Ok(format!(
            "OK plot #{} town={} growth={} stress={} mature={} moisture={}\n",
            plot.id(),
            plot.town(),
            plot.growth(),
            plot.stress(),
            plot.is_mature(),
            c.soil_moisture_mu
        )
        .into_bytes());
    }
    let mire = state
        .mire()
        .cells()
        .find(|(tile, _)| *tile == (x, y))
        .map_or(0, |(_, charge)| charge);
    Ok(format!(
        "OK ({x},{y}) {:?} elev={} water={} lava={} ice={} temp={} veg={} durability={} mire={mire}\n",
        c.material, c.elevation_cm, c.water_mu, c.lava_mu, c.ice_mu, c.temp_d10, c.vegetation_mu, c.durability
    )
    .into_bytes())
}

fn live_choir(state: &World) -> Vec<aetherbox::soundscape::ChoirObservation> {
    use aetherbox::{civilizations::Relation, soundscape::ChoirObservation};
    use eidolith::nexus::DeterministicRng;
    let civ = state.civilizations();
    let towns = civ.towns();
    if towns.iter().filter(|t| t.residents > 0).count() < 2 {
        return Vec::new();
    }
    towns
        .iter()
        .filter(|t| t.residents > 0)
        .take(8)
        .map(|t| {
            let mut peace = 0i16;
            let mut war = 0i16;
            for other in towns
                .iter()
                .filter(|other| other.id != t.id && other.residents > 0)
            {
                match civ.relation(t.id, other.id) {
                    Some(Relation::Trade) => peace += 1,
                    Some(Relation::War) => war += 1,
                    _ => {}
                }
            }
            let mut rng =
                DeterministicRng::new(state.seed() ^ 0x4348_4f49_5200_0001 ^ u64::from(t.id));
            ChoirObservation {
                phase: (rng.next_u64() as u16)
                    .wrapping_add((state.tick() as u16).wrapping_mul(713)),
                trust: (100 + peace * 35 - war * 60 - i16::from(t.hungry_ticks.min(50) as u8))
                    .clamp(0, 255) as u8,
                drift: ((rng.next_u64() as i16) % 9).saturating_mul(1 + war * 3),
            }
        })
        .collect()
}

fn parse_power(name: &str) -> Result<aetherbox::powers::Power, Box<dyn Error>> {
    use aetherbox::powers::Power as P;
    Ok(match name {
        "raise-bench" => P::RaiseBench,
        "lower-basin" => P::LowerBasin,
        "rain-halo" => P::RainHalo,
        "quench-halo" => P::QuenchHalo,
        "seed-blessing" => P::SeedBlessing,
        "stone-shelter" => P::StoneShelter,
        "guiding-stream" => P::GuidingStream,
        "faultwake" => P::Faultwake,
        "storm-arc" => P::StormArc,
        "starfall" => P::Starfall,
        "rime-veil" => P::RimeVeil,
        "dryspell" => P::Dryspell,
        "mendstone" => P::Mendstone,
        "thawtouch" => P::Thawtouch,
        _ => return Err("unknown power".into()),
    })
}

fn step_with_oracle(
    state: &mut World,
    journal: &mut Journal,
    watch: &mut aetherbox::observatory::Observatory,
) -> Result<(), Box<dyn Error>> {
    let start = std::time::Instant::now();
    journal.advance(state)?;
    watch.record(
        state,
        Some(start.elapsed().as_micros().min(u128::from(u64::MAX)) as u64),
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
