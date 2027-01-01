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
    let target =
        std::path::PathBuf::from(std::env::var_os("AETHERBOX_FILM").expect("new capture path"));
    std::fs::create_dir(&target)?;
    let family = std::env::var_os("AETHERBOX_FAMILY_FILM");
    let p = if let Some(path) = &family {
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
    let mut zoom = 1.;
    action(5, 0., 0., 1.);
    let start = Instant::now();
    for i in 0..FRAMES {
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
        let mut output = BufWriter::new(std::fs::File::create(target.join(format!("{i}.abq1")))?);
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
        writeln!(record, "{i},{tick},{n}")?;
        if i == FRAMES - 1 {
            assert_eq!(tick, if family.is_some() { 725 } else { 90 });
        }
    }
    record.flush()
}
