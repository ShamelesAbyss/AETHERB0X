// SPDX-License-Identifier: Apache-2.0
//! Opt-in CPU scene checks. This diagnostic samples the application's draw
//! packets, not a swapchain. It cannot validate Vulkan, device frame times or
//! Android controls. Only compiled by the Rust unit-test target.
use super::*;
use crate::{
    civilizations::Culture,
    journal::{Command, Journal, Receipt},
    Preset,
};
use eidolith_prometheus::png::encode_rgba_png;
use std::{io::Write, path::PathBuf, time::Instant};

fn snapshot(atlas: &StudioAtlas, pane: [u16; 2], quads: &[LumenQuadInstance]) -> Vec<u8> {
    let [w, h] = pane.map(usize::from);
    let mut image = [20, 39, 59, 255].repeat(w * h);
    for q in quads {
        assert!(
            matches!(q.flags, 0 | 2),
            "unexpected atlas in world-only capture"
        );
        let col = |i: f32| i.round() as usize;
        for y in col(q.y0)..col(q.y1) {
            let t = ((y as f32 + 0.5 - q.y0) / (q.y1 - q.y0)).clamp(0., 1.);
            let mix = |a: f32, b: f32| a + (b - a) * t;
            let sy = (mix(q.v0, q.v1) * atlas.image.height as f32) as usize;
            let rgb = [mix(q.tr, q.br), mix(q.tg, q.bg), mix(q.tb, q.bb)];
            for x in col(q.x0)..col(q.x1) {
                let src = if q.flags == 2 {
                    let s = ((x as f32 + 0.5 - q.x0) / (q.x1 - q.x0)).clamp(0., 1.);
                    let sx = ((q.u0 + (q.u1 - q.u0) * s) * atlas.image.width as f32) as usize;
                    atlas.image.get(sx, sy)
                } else {
                    [255; 4]
                };
                let alpha = mix(q.ta, q.ba) * f32::from(src[3]) / 255.;
                let off = 4 * (y * w + x);
                for i in 0..3 {
                    let old = f32::from(image[off + i]);
                    image[off + i] =
                        (old + alpha * (f32::from(src[i]) * rgb[i] - old)).round() as u8;
                }
            }
        }
    }
    encode_rgba_png(w as u32, h as u32, &image)
}

#[test]
#[ignore = "CPU reference only. Writes a fresh, labeled local gallery under ASTRA_EVIDENCE"]
fn street_gallery() {
    let folder = PathBuf::from(std::env::var_os("ASTRA_EVIDENCE").unwrap())
        .join(format!("cpu-reference-{}", std::process::id()));
    std::fs::create_dir(&folder).unwrap();
    println!("CPU packet preview at {}", folder.display());
    let (seed, preset, side) = (9181, Preset::Watershed, 64);
    let mut world = World::new_frontier(seed, preset, side).unwrap();
    let mut journal = Journal::new_frontier(seed, preset, side).unwrap();
    let atlas = StudioAtlas::bake(seed).unwrap();
    // Use the four legal sites in the population replay regression. This
    // fixture adds neither wild animals nor orders after founding.
    let centers = [
        (Culture::Verdant, 31, 33),
        (Culture::Stonekin, 34, 29),
        (Culture::Emberborn, 28, 29),
        (Culture::Dawnfolk, 33, 23),
    ];
    for (culture, x, y) in centers {
        assert!(matches!(
            journal.commit(&mut world, Command::Found { x, y, culture }),
            Ok(Receipt::Found(_))
        ));
    }
    let pane = [864, 864];
    println!("Founded at {centers:?}");
    let mut march_tick = None;
    for tick in 0..=240 {
        if tick > 0 {
            journal.advance(&mut world).unwrap()
        }
        let c = world.civilizations();
        let march = (march_tick.is_none()
            || march_tick.is_some_and(|t| tick == t + 4 || tick == t + 8))
        .then(|| {
            c.campaigns()
                .iter()
                .find(|army| {
                    army.phase == crate::civilizations::CampaignPhase::March
                        && tick > army.ordered + 6
                })
                .and_then(|army| {
                    c.workers().iter().find(|w| {
                        w.hp > 0
                            && army.roster.contains(&w.id)
                            && c.campaign_role(w.id).is_some_and(|(_, command)| command)
                    })
                })
        })
        .flatten();
        if !matches!(tick, 0 | 64 | 136 | 168 | 224) && march.is_none() {
            if tick >= 224 && march_tick.is_some() {
                break;
            }
            continue;
        }
        if let Some(commander) = march {
            for army in c.campaigns() {
                println!(
                    "Town {} vs {} · {:?} · roster {:?} · leader {}",
                    army.origin, army.target, army.phase, army.roster, army.ruler
                );
            }
            println!(
                "Active march at tick {tick}: commander {} at {},{}",
                commander.id, commander.x, commander.y
            );
            march_tick.get_or_insert(tick);
        }
        let anchor = c.towns().first().unwrap();
        let before = world.canonical_bytes().unwrap();
        println!(
            "Tick {tick} · {} workers · {} buildings · {} farms · {} lanes · {} hauling",
            c.workers().len(),
            c.buildings().len(),
            c.fields().len(),
            c.lanes().len(),
            c.workers().iter().filter(|w| c.is_hauling(w.id)).count()
        );
        for span in [64, 22, 9, 5] {
            let mut camera = Camera::fit(side, pane);
            camera.focus(
                side,
                pane,
                march.map_or([anchor.x, anchor.y - 4], |w| [w.x, w.y]),
                Some(span as f32),
            );
            let at = Instant::now();
            let packets = styled_frame(&world, &atlas, camera, pane);
            println!(
                "{span} tiles · {} packets · {:?} CPU generation",
                packets.len(),
                at.elapsed()
            );
            assert!(packets.len() < crate::view::MAX_FRAME_QUADS - 2500);
            if span == 9 && march.is_some() {
                let [l, v, r, b] = atlas.uv(crate::studio::StudioFrame::Standard);
                assert!(
                    packets.iter().any(|q| q.flags == 2
                        && (q.u0.min(q.u1) - l).abs() < 1e-5
                        && (q.u0.max(q.u1) - r).abs() < 1e-5
                        && (q.v0 - v).abs() < 1e-5
                        && (q.v1 - b).abs() < 1e-5),
                    "no standard at tick {tick}"
                );
            }
            let png = snapshot(&atlas, pane, &packets);
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(folder.join(format!("cpu-{tick}-{span}.png")))
                .unwrap()
                .write_all(&png)
                .unwrap();
        }
        if tick == 224 {
            let tall = [540, 1080];
            let camera = Camera::fit(side, tall);
            let packets = styled_frame(&world, &atlas, camera, tall);
            let png = snapshot(&atlas, tall, &packets);
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(folder.join("cpu-fitted-portrait.png"))
                .unwrap()
                .write_all(&png)
                .unwrap();
        }
        assert_eq!(before, world.canonical_bytes().unwrap());
    }
    println!(
        "Final campaign starts and finishes {:?}",
        world.civilizations().campaign_counts()
    );
}
