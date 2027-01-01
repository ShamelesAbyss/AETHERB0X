//! Cut a channel between two natural waterways. Compare against the same
//! untouched world at the same tick, then cold-open and continue both saves.
//! cargo run --locked --offline --example river_diversion -- NEW_OUTPUT_DIR
//! The optional directory receives local CPU previews and native journals.
use aetherbox::{
    journal::{Command, Journal},
    presentation::styled_frame,
    studio::StudioAtlas,
    studio_view::STUDIO_TEXTURE_SELECTOR,
    view::Camera,
    Preset, Ruleset, Tool, World,
};
use eidolith_prometheus::png::{encode_rgba_png, ImageRgba};
use std::{error::Error, fs, path::PathBuf};

const SEED: u64 = 9181;
const SIDE: u16 = 64;
const Y: u16 = 22;
const CHANNEL: std::ops::RangeInclusive<u16> = 20..=27;

// CPU nearest-neighbor rendering of the same styled packets as the game.
// No hand-painted water, labels or replacement sprites. No device capture.
fn preview(w: &World, studio: &StudioAtlas, detail: bool) -> Vec<u8> {
    let pane = if detail { [864, 504] } else { [896; 2] };
    let mut cam = Camera::fit(SIDE, pane);
    if detail {
        cam.focus(SIDE, pane, [23, Y], Some(12.));
    }
    let [width, height] = pane.map(usize::from);
    let mut img = ImageRgba::new(width, height, [8, 14, 24, 255]);
    let tex = &studio.image;
    let index = |t: f32, n: usize| ((t * n as f32) as usize).min(n - 1);
    for q in styled_frame(w, studio, cam, pane) {
        let top = [q.tr, q.tg, q.tb, q.ta];
        let bottom = [q.br, q.bg, q.bb, q.ba];
        for y in q.y0.round() as usize..height.min(q.y1.round() as usize) {
            let v = (y as f32 + 0.5 - q.y0) / (q.y1 - q.y0);
            for x in q.x0.round() as usize..width.min(q.x1.round() as usize) {
                let u = (x as f32 + 0.5 - q.x0) / (q.x1 - q.x0);
                let texel = if q.flags == STUDIO_TEXTURE_SELECTOR {
                    tex.get(
                        index(q.u0 + u * (q.u1 - q.u0), tex.width),
                        index(q.v0 + v * (q.v1 - q.v0), tex.height),
                    )
                } else {
                    [255; 4]
                };
                img.blend(
                    x,
                    y,
                    std::array::from_fn(|i| {
                        let tint = top[i] + (bottom[i] - top[i]) * v;
                        (f32::from(texel[i]) * tint).round() as u8
                    }),
                );
            }
        }
    }
    encode_rgba_png(width as u32, height as u32, &img.data)
}

fn report(label: &str, w: &World) -> (usize, u32) {
    let water = |x| w.cell(x, Y).unwrap().water_mu;
    let wet = CHANNEL.filter(|&x| water(x) > 0).count();
    let water_mu: u32 = CHANNEL.map(water).sum();
    let navigable = CHANNEL.filter(|&x| water(x) >= 160).count();
    println!("{label:9} tick {:>3}   wet {wet}/8   depth >=160 {navigable}/8   channel {water_mu:>5} mu   x=19..28 {:?}",w.tick(),(19..=28).map(water).collect::<Vec<_>>());
    (wet, water_mu)
}

fn main() -> Result<(), Box<dyn Error>> {
    let output = std::env::args_os().nth(1).map(PathBuf::from);
    let atlas = if let Some(dir) = &output {
        fs::create_dir(dir)?;
        Some(StudioAtlas::bake(SEED)?)
    } else {
        None
    };
    let capture = |name: &str, w: &World, j: &Journal, detail: bool| -> std::io::Result<()> {
        if let (Some(dir), Some(studio)) = (&output, &atlas) {
            fs::write(dir.join(format!("{name}.png")), preview(w, studio, detail))?;
            fs::write(dir.join(format!("{name}.abj8")), j.encode())?;
        }
        Ok(())
    };
    let mut control = Journal::new_with_ruleset(SEED, Preset::Watershed, SIDE, Ruleset::V020)?;
    let mut natural = World::new_with_ruleset(SEED, Preset::Watershed, SIDE, Ruleset::V020)?;
    let (mut edited, mut diverted) = Journal::reopen(&control.encode())?;
    println!("Watershed {SIDE}x{SIDE} seed {SEED}. Lower each tile (20..=27, {Y}) once. No rain.");
    assert_eq!(report("before", &natural), (0, 0));
    capture("watershed", &natural, &control, false)?;
    capture("before", &natural, &control, true)?;
    for x in CHANNEL {
        edited.commit(
            &mut diverted,
            Command::Terrain {
                x,
                y: Y,
                tool: Tool::Lower,
            },
        )?;
    }
    assert_eq!(report("cut", &diverted), (0, 0));
    for tick in 1..=48 {
        control.advance(&mut natural)?;
        edited.advance(&mut diverted)?;
        if matches!(tick, 1 | 4 | 12 | 24 | 48) {
            report("untouched", &natural);
            report("diverted", &diverted);
        }
        if tick == 1 {
            assert!(diverted.cell(20, Y).unwrap().water_mu > 0);
            assert!(diverted.cell(19, Y).unwrap().water_mu < natural.cell(19, Y).unwrap().water_mu);
        }
    }
    for x in CHANNEL {
        assert_eq!(natural.cell(x, Y).unwrap().water_mu, 0);
        assert!(diverted.cell(x, Y).unwrap().water_mu > 0);
    }
    capture("untouched", &natural, &control, true)?;
    capture("diverted", &diverted, &edited, true)?;
    for (j, w) in [(&mut control, &mut natural), (&mut edited, &mut diverted)] {
        let (mut reopened, mut cold) = Journal::reopen(&j.encode())?;
        assert_eq!(reopened.encode(), j.encode());
        reopened.advance(&mut cold)?;
        j.advance(w)?;
        assert_eq!(cold.canonical_bytes()?, w.canonical_bytes()?);
    }
    println!("Both histories reopened and continued identically at tick 49.");
    Ok(())
}
