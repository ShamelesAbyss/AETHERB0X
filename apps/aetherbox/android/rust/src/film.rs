// SPDX-License-Identifier: Apache-2.0
//! Opt-in host capture, never linked into the application. The Android C ABI
//! supplies both the atlas and every ABQ1 packet. No device or WSI claims.
use super::*;
use std::io::{BufWriter, Write};
use std::time::{Duration, Instant};

const EDGE: u32 = 960;
const FRAMES: u32 = 360;
const RATE: u32 = 30;

#[test]
#[ignore = "writes 12 seconds of host draw packets to a new AETHERBOX_FILM directory"]
fn landfall_film() -> std::io::Result<()> {
    record(false)
}

#[test]
#[ignore = "writes two time-lapse views of the same Android Frontier to a new AETHERBOX_FILM directory"]
fn frontier_film() -> std::io::Result<()> {
    record(true)
}

fn record(frontier: bool) -> std::io::Result<()> {
    let target =
        std::path::PathBuf::from(std::env::var_os("AETHERBOX_FILM").expect("new capture path"));
    std::fs::create_dir(&target)?;
    let family = std::env::var_os("AETHERBOX_FAMILY_FILM");
    let p = if frontier {
        assert!(family.is_none(), "Frontier starts from a fresh world");
        ab_android_create_sized(9181, 0x709, false, 64)
    } else if let Some(path) = &family {
        let journal = std::fs::read(path)?;
        // SAFETY: the entire immutable journal is live until reopen returns.
        unsafe { ab_android_reopen(journal.as_ptr(), journal.len()) }
    } else {
        ab_android_create(9181, 0x309, false)
    };
    assert!(!p.is_null());
    struct Owner(*mut Host);
    impl Drop for Owner {
        fn drop(&mut self) {
            // SAFETY: the handle belongs to this test thread until its return.
            unsafe { ab_android_destroy(self.0) }
        }
    }
    let _owner = Owner(p);
    if family.is_some() {
        assert_eq!(unsafe { ab_android_tick(p) }, 680);
    }
    // SAFETY: one live owner, no concurrent calls. Atlas metadata and pixel
    // buffers are initialized, disjoint and sized according to the query.
    let (mut width, mut height) = (0, 0);
    let len = unsafe { ab_android_atlas(p, &mut width, &mut height, ptr::null_mut(), 0) };
    assert!(len > 0 && len == (width * height * 4) as usize);
    let mut atlas = vec![0; len];
    assert_eq!(
        unsafe { ab_android_atlas(p, &mut width, &mut height, atlas.as_mut_ptr(), len) },
        len
    );
    let mut texture = BufWriter::new(std::fs::File::create(target.join("atlas.rgba"))?);
    texture.write_all(&width.to_le_bytes())?;
    texture.write_all(&height.to_le_bytes())?;
    texture.write_all(&atlas)?;
    texture.flush()?;

    // SAFETY: obtain a copy, dropping the host borrow before the next ABI call.
    let (id, x, y, other_x, other_y) = unsafe {
        let towns = (&*p).world.civilizations().towns();
        let home = &towns[0];
        let next = towns.iter().skip(1).max_by_key(|town| town.x).unwrap();
        (home.id, home.x, home.y, next.x, next.y)
    };
    let action = |op, x, y, value| {
        // SAFETY: only this thread calls the owned handle.
        assert_eq!(
            unsafe { ab_android_action(p, EDGE, EDGE, op, x, y, value) },
            1
        );
    };
    let mut data = vec![0.; 16 * MAX_QUADS];
    let mut flags = vec![0; MAX_QUADS];
    let mut record = BufWriter::new(std::fs::File::create(target.join("frames.csv"))?);
    writeln!(record, "frame,tick,quads")?;
    let mut census = if frontier {
        action(11, 0., 0., 1.);
        Some(BufWriter::new(std::fs::File::create(
            target.join("census.txt"),
        )?))
    } else {
        None
    };
    let mut zoom = 1.;
    action(5, 0., 0., if frontier { 0. } else { 1. });
    let start = Instant::now();
    for i in 0..FRAMES {
        let mut frame = i;
        if let Some(log) = census.as_mut() {
            // Fixed completed-tick views, not a device frame-rate test.
            // Frames 0..239 show city growth at one frame per tick.
            // Frames 240..359 take a second view of ticks 120..239
            // immediately after their wide shot, with no intervening step.
            let close = i >= 120 && i % 2 == 1;
            let tick = if i < 120 { i } else { 120 + (i - 120) / 2 };
            if !close && tick > 0 {
                action(0, 0., 0., 0.);
            }
            frame = if close { 120 + tick } else { tick };
            let (span, dx, dy) = if close {
                (7.5, 1.5, 0.5)
            } else {
                (22., 0.5, 2.5)
            };
            action(4, 0., 0., 0.);
            action(2, 480., 480., 64. / span);
            action(1, dx * EDGE as f32 / span, dy * EDGE as f32 / span, 0.);
            // SAFETY: this thread owns the host. No ABI call overlaps this read.
            let world = unsafe { &(*p).world };
            assert_eq!(world.tick(), u64::from(tick));
            if !close {
                let civ = world.civilizations();
                write!(log, "{} ", census::summary(world))?;
                for town in civ.towns().iter().filter(|t| t.residents > 0) {
                    write!(
                        log,
                        "town={}:{}@{},{} capital={} protector={:?} ",
                        town.id,
                        civ.population(town.id),
                        town.x,
                        town.y,
                        world.capital_of(town.id),
                        world.protector_of(town.id)
                    )?;
                }
                for army in civ.campaigns() {
                    write!(
                        log,
                        "army={}->{} phase={:?} ruler={} ",
                        army.origin, army.target, army.phase, army.ruler
                    )?;
                    for w in civ
                        .workers()
                        .iter()
                        .filter(|w| w.hp > 0 && army.roster.contains(&w.id))
                    {
                        write!(log, "soldier={}@{},{} ", w.id, w.x, w.y)?;
                    }
                }
                writeln!(log)?;
            }
        } else {
            // Pace input to allow the real presentation clock to interpolate.
            let deadline = start + Duration::from_secs_f64(f64::from(i) / f64::from(RATE));
            thread::sleep(deadline.saturating_duration_since(Instant::now()));
            if family.is_some() {
                // Begin with the imported Year 22 world. All moves are normal
                // Follow actions with the same IDs used by the Android journey.
                if i % 90 == 0 {
                    let subject = [22, 18, 6, 14][i as usize / 90];
                    action(12, 0., 0., -(subject as f32));
                }
                if i % 8 == 7 {
                    action(0, 0., 0., 0.);
                }
            } else {
                if i % 4 == 0 {
                    action(0, 0., 0., 0.);
                }
                if i == 35 {
                    action(11, 0., 0., 1.);
                }
                if (45..=135).contains(&i) {
                    // Touch-equivalent approach to a settlement. The logarithmic
                    // ramp eases in and out at constant perceived magnification.
                    let t = (i - 45) as f32 / 90.;
                    let target_zoom = (64.0f32 / 14.).powf(t * t * (3. - 2. * t));
                    let k = target_zoom / zoom;
                    let half = EDGE as f32 * 0.5;
                    action(2, half, half, k);
                    // Integrating (k-1) per frame while zooming from 64 to 14
                    // visible tiles moves by the full offset at the end of the ramp.
                    let offset =
                        |tile: u16| (31.5 - f32::from(tile)) * EDGE as f32 / (64. - 14.) * (k - 1.);
                    action(1, offset(x), offset(y), 0.);
                    zoom = target_zoom;
                }
                if i == 136 {
                    action(12, 0., 0., id as f32);
                }
                if (181..=225).contains(&i) {
                    let t = (i - 181) as f32 / 44.;
                    let target_zoom = (64.0f32 / 14.) * 1.85f32.powf(t * t * (3. - 2. * t));
                    action(2, 480., 480., target_zoom / zoom);
                    zoom = target_zoom;
                }
                if (262..=324).contains(&i) {
                    // Pan upstream to the easternmost other settlement.
                    let ease = |t: f32| t * t * (3. - 2. * t);
                    let index = (i - 262) as f32;
                    let delta = ease(index / 62.) - ease((index - 1.).max(0.) / 62.);
                    let scale = EDGE as f32 / 64. * zoom * delta;
                    action(
                        1,
                        (f32::from(x) - f32::from(other_x)) * scale,
                        (f32::from(y) - f32::from(other_y)) * scale,
                        0.,
                    );
                }
            }
        }
        // SAFETY: independent initialized arrays, sized for the ABI's maximum.
        let n = unsafe {
            ab_android_frame(
                p,
                EDGE,
                EDGE,
                data.as_mut_ptr(),
                flags.as_mut_ptr(),
                MAX_QUADS,
            )
        };
        assert!((1..=MAX_QUADS).contains(&n) && flags[..n].contains(&2));
        let mut output =
            BufWriter::new(std::fs::File::create(target.join(format!("{frame}.abq1")))?);
        output.write_all(b"ABQ1")?;
        for v in [EDGE, EDGE, n as u32] {
            output.write_all(&v.to_le_bytes())?;
        }
        for (q, flag) in data.chunks_exact(16).zip(&flags).take(n) {
            for f in q {
                output.write_all(&f.to_le_bytes())?;
            }
            output.write_all(&flag.to_le_bytes())?;
        }
        output.flush()?;
        let tick = unsafe { ab_android_tick(p) };
        writeln!(record, "{frame},{tick},{n}")?;
        if i == FRAMES - 1 {
            assert_eq!(
                tick,
                if frontier {
                    239
                } else if family.is_some() {
                    725
                } else {
                    90
                }
            );
        }
    }
    if let Some(log) = census.as_mut() {
        log.flush()?;
    }
    record.flush()
}

/// Additional opt-in evidence for late play. All pictures come from the
/// Android host's normal world, atlas and completed-tick presentation.
struct TownTake {
    dir: std::path::PathBuf,
    record: std::fs::File,
    index: u32,
}
impl TownTake {
    fn fresh(path: std::path::PathBuf) -> std::fs::File {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .unwrap()
    }
    fn new(path: std::ffi::OsString, atlas: &StudioAtlas) -> Self {
        let dir = std::path::PathBuf::from(path);
        std::fs::create_dir(&dir).unwrap();
        let mut file = Self::fresh(dir.join("atlas.rgba"));
        for n in [atlas.image.width, atlas.image.height] {
            file.write_all(&(n as u32).to_le_bytes()).unwrap();
        }
        file.write_all(&atlas.image.data).unwrap();
        let record = Self::fresh(dir.join("views.txt"));
        Self {
            dir,
            record,
            index: 0,
        }
    }
    fn picture(
        &mut self,
        world: &World,
        atlas: &StudioAtlas,
        tile: [u16; 2],
        span: f32,
        label: &str,
    ) {
        let pane = [EDGE as u16; 2];
        let mut camera = Camera::explore(world.side(), pane);
        camera.focus(world.side(), pane, tile, Some(span));
        let mut ui = WorldUi::compact();
        ui.observe(true);
        let quads = ui.frame_at_progress(world, atlas, camera, pane, 1.);
        assert!(!quads.is_empty() && quads.len() < MAX_QUADS && self.index < 360);
        let mut file = BufWriter::new(Self::fresh(self.dir.join(format!("{}.abq1", self.index))));
        file.write_all(b"ABQ1").unwrap();
        for n in [EDGE, EDGE, quads.len() as u32] {
            file.write_all(&n.to_le_bytes()).unwrap();
        }
        for q in &quads {
            for value in [
                q.x0, q.y0, q.x1, q.y1, q.u0, q.v0, q.u1, q.v1, q.tr, q.tg, q.tb, q.ta, q.br, q.bg,
                q.bb, q.ba,
            ] {
                file.write_all(&value.to_le_bytes()).unwrap();
            }
            file.write_all(&q.flags.to_le_bytes()).unwrap();
        }
        file.flush().unwrap();
        write!(
            self.record,
            "frame={} label={label} x={} y={} span={span} quads={} {}",
            self.index,
            tile[0],
            tile[1],
            quads.len(),
            census::summary(world)
        )
        .unwrap();
        for town in world
            .civilizations()
            .towns()
            .iter()
            .filter(|t| t.x == tile[0] && t.y == tile[1])
        {
            let civ = world.civilizations();
            write!(
                self.record,
                " town={} residents={} fort_hp={} capital={} protector={:?}",
                town.id,
                civ.population(town.id),
                civ.fort_hp(town.id),
                world.capital_of(town.id),
                world.protector_of(town.id)
            )
            .unwrap();
            for w in civ
                .workers()
                .iter()
                .filter(|w| w.hp > 0 && w.x.abs_diff(town.x) + w.y.abs_diff(town.y) <= 1)
            {
                write!(
                    self.record,
                    " nearby={}:{}@{},{}:{:?}",
                    w.id, w.town, w.x, w.y, w.job
                )
                .unwrap();
            }
        }
        writeln!(self.record).unwrap();
        self.index += 1;
    }
}

/// Exercise a real growing world, without adding any residents for the test.
/// The HUD must remain present and identical across all camera scales on one
/// orientation, even where the renderer has to thin out incidental scenery.
#[test]
#[ignore = "long Android-host street density and HUD budget measurement"]
fn frontier_stress() {
    let p = ab_android_create_sized(9181, 0x709, false, 64);
    assert!(!p.is_null());
    struct Owner(*mut Host);
    impl Drop for Owner {
        fn drop(&mut self) {
            // SAFETY: this test owns the live handle and never moves it to another thread.
            unsafe { ab_android_destroy(self.0) }
        }
    }
    let _owner = Owner(p);
    // SAFETY: exclusive access on the creating thread, with no overlapping ABI calls.
    let host = unsafe { &mut *p };
    let world = &mut host.world;
    let ui = &mut host.ui;
    let atlas = &host.atlas;
    let mut most = 0;
    let mut peak = 0;
    let mut min_hud = MAX_QUADS;
    // An optional fresh directory enables the longer, fixed-camera take.
    let mut take = std::env::var_os("AETHERBOX_TOWN_TAKE").map(|path| TownTake::new(path, atlas));
    let last = if take.is_some() { 1856 } else { 1300 };
    let mut transfer = None;
    for tick in 0..=last {
        if tick != 0 {
            host.journal.advance(world).unwrap();
        }
        if let Some(output) = &mut take {
            if transfer.is_none() {
                if let Some((subject, lord, center)) =
                    world.civilizations().towns().iter().find_map(|t| {
                        world
                            .protector_of(t.id)
                            .map(|lord| (t.id, lord, [t.x, t.y]))
                    })
                {
                    println!("First submission tick={tick} subject={subject} lord={lord} center={center:?}");
                    transfer = Some((tick, center));
                    let other = ab_android_create_sized(9181, 0x709, false, 64);
                    assert!(!other.is_null());
                    let _other = Owner(other);
                    // SAFETY: this second host is independently owned here.
                    let prior = unsafe { &mut *other };
                    for n in 0..tick {
                        if matches!(tick - n, 1 | 4 | 8) {
                            assert!(prior.world.protector_of(subject).is_none());
                            output.picture(&prior.world, &prior.atlas, center, 7.5, "before");
                        }
                        prior.journal.advance(&mut prior.world).unwrap();
                    }
                    assert_eq!(
                        prior.world.canonical_bytes().unwrap(),
                        world.canonical_bytes().unwrap()
                    );
                }
            }
            if let Some((at, center)) = transfer {
                if matches!(tick - at, 0 | 1 | 4 | 8 | 16 | 32) {
                    output.picture(world, atlas, center, 7.5, "after");
                }
            }
        }
        if tick % 64 != 0 && tick != last {
            continue;
        }
        most = most.max(
            world
                .civilizations()
                .workers()
                .iter()
                .filter(|w| w.hp > 0)
                .count(),
        );
        if tick != last && tick % 256 != 0 && (take.is_some() || most < 1500) {
            continue;
        }
        let before = world.canonical_bytes().unwrap();
        println!("{}", census::summary(world));
        if let Some(output) = &mut take {
            for span in [64., 26., 9.] {
                output.picture(world, atlas, [31, 31], span, "growth");
            }
        }
        for pane in [[864, 1728], [1728, 864]] {
            let mut tail = None;
            for span in [64., 26., 9., 4.] {
                let mut camera = Camera::explore(64, pane);
                camera.focus(64, pane, [31, 31], Some(span));
                ui.observe(true);
                let at = Instant::now();
                let world_only = ui.frame_at_progress(world, atlas, camera, pane, 1.);
                let elapsed = at.elapsed();
                ui.observe(false);
                let full = ui.frame_at_progress(world, atlas, camera, pane, 1.);
                assert!(
                    full.starts_with(&world_only),
                    "lost world packets at {tick}"
                );
                assert!(world_only.len() <= MAX_QUADS - 2000 && full.len() < MAX_QUADS);
                let hud = &full[world_only.len()..];
                assert!(!hud.is_empty(), "missing compact HUD");
                assert_eq!(
                    tail.get_or_insert_with(|| hud.to_vec()).as_slice(),
                    hud,
                    "HUD changed with zoom"
                );
                assert!(full.iter().all(|q| q.x0 >= 0.
                    && q.y0 >= 0.
                    && q.x0 < q.x1
                    && q.y0 < q.y1
                    && q.x1 <= f32::from(pane[0])
                    && q.y1 <= f32::from(pane[1])));
                peak = peak.max(full.len());
                min_hud = min_hud.min(hud.len());
                println!(
                    "pane={pane:?} span={span} world={} hud={} host_packet_elapsed={elapsed:?}",
                    world_only.len(),
                    hud.len()
                );
            }
        }
        assert_eq!(before, world.canonical_bytes().unwrap());
        if most >= 1500 && take.is_none() {
            break;
        }
    }
    println!("peak_live={most} peak_total_packets={peak} min_hud_packets={min_hud}");
    if let Some(output) = take {
        println!("frames={} first_submission={transfer:?}", output.index);
    }
    assert!(most >= 1000, "insufficient residents for the density probe");
}
