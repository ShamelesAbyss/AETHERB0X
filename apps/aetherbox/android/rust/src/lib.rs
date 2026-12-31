// SPDX-License-Identifier: Apache-2.0
//! Trusted in-process C ABI for the Android host; unsafe stays outside the game crate.
use aetherbox::{
    journal::{Command, Journal, Receipt},
    presentation::{Tap, WorldUi},
    soundscape,
    studio::StudioAtlas,
    view::Camera,
    Preset, World,
};
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    ptr, slice,
    thread::{self, ThreadId},
};

const MAX_QUADS: usize = 16_384;
const MAX_ATLAS_EDGE: usize = 1024;
const MAX_ATLAS_BYTES: usize = MAX_ATLAS_EDGE * MAX_ATLAS_EDGE * 4;
const CUE_MS: u32 = 360;
const CUE_SAMPLES: usize = CUE_MS as usize * (soundscape::SAMPLE_RATE as usize / 1_000) * 2;

pub struct Host {
    owner: ThreadId,
    world: World,
    atlas: StudioAtlas,
    ui: WorldUi,
    journal: Journal,
    camera: Option<Camera>,
}

fn boundary<T>(fallback: T, body: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or(fallback)
}

impl Host {
    fn camera(&mut self, pane: [u16; 2]) -> &mut Camera {
        self.camera
            .get_or_insert_with(|| Camera::fit(self.world.side(), pane))
    }
}

fn pane(w: u32, h: u32) -> Option<[u16; 2]> {
    ((1..=2048).contains(&w) && (1..=2048).contains(&h)).then_some([w as u16, h as u16])
}

#[no_mangle]
pub extern "C" fn ab_android_create(seed: u64, preset: u32, ecology: bool) -> *mut Host {
    boundary(ptr::null_mut(), || {
        let Some(preset) = [Preset::Continents, Preset::Archipelago, Preset::Ring, Preset::BoxWorld, Preset::Wasteland, Preset::Custom]
            .get(preset as usize).copied() else { return ptr::null_mut() };
        let side = if ecology { 96 } else { 64 };
        let Ok(mut world) = World::new(seed, preset, side) else {
            return ptr::null_mut();
        };
        let Ok(atlas) = StudioAtlas::bake(seed) else {
            return ptr::null_mut();
        };
        let Ok(mut journal) = Journal::new(seed, preset, side) else {
            return ptr::null_mut();
        };
        if ecology && !matches!(
            journal.commit(&mut world, Command::Populate { requested: 10_000 }),
            Ok(Receipt::Populated(admitted)) if admitted > 0
        ) {
            return ptr::null_mut();
        }
        Box::into_raw(Box::new(Host {
            owner: thread::current().id(),
            world,
            atlas,
            ui: WorldUi::default(),
            journal,
            camera: None,
        }))
    })
}

// Load is side-effect-free for an existing host. The caller may stage the
// candidate's atlas, then swap handles only after the complete replay succeeds.
#[no_mangle]
pub unsafe extern "C" fn ab_android_reopen(data: *const u8, len: usize) -> *mut Host {
    boundary(ptr::null_mut(), || {
        if data.is_null() || !(32..=aetherbox::journal::MAX_BYTES).contains(&len) {
            return ptr::null_mut();
        }
        let bytes = unsafe { slice::from_raw_parts(data, len) };
        let Ok((journal, world)) = Journal::reopen(bytes) else {
            return ptr::null_mut();
        };
        let Ok(atlas) = StudioAtlas::bake(world.seed()) else {
            return ptr::null_mut();
        };
        Box::into_raw(Box::new(Host {
            owner: thread::current().id(),
            world,
            atlas,
            ui: WorldUi::default(),
            journal,
            camera: None,
        }))
    })
}

#[no_mangle]
pub unsafe extern "C" fn ab_android_save(p: *mut Host, out: *mut u8, cap: usize) -> usize {
    boundary(0, || {
        let Some(host) = (unsafe { own(p) }) else {
            return 0;
        };
        let bytes = host.journal.encode();
        if !(32..=aetherbox::journal::MAX_BYTES).contains(&bytes.len()) {
            return 0;
        }
        if !out.is_null() {
            if cap < bytes.len() {
                return 0;
            }
            unsafe {
                ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len());
            }
        }
        bytes.len()
    })
}

// A null output explicitly discards pending cues (mute, pause or world switch).
// Restore never carries old audio state. A single real event becomes one bounded
// nonmusical 360ms stereo clip; no choir, background music or render-triggered cues.
#[no_mangle]
pub unsafe extern "C" fn ab_android_cue(p: *mut Host, out: *mut f32, cap: usize) -> usize {
    boundary(0, || {
        let Some(host) = (unsafe { own(p) }) else { return 0 };
        if !out.is_null() && cap < CUE_SAMPLES { return 0; }
        let Some(mut event) = host.world.take_sound_events().pop() else { return 0 };
        if out.is_null() { return 0; }
        event.at_ms = 0;
        let pcm = soundscape::synthesize(host.world.seed(), &[event], &[], CUE_MS);
        if pcm.len()!=CUE_SAMPLES || pcm.iter().any(|v| !v.is_finite() || v.abs()>1.0) {
            return 0;
        }
        unsafe {ptr::copy_nonoverlapping(pcm.as_ptr(),out,CUE_SAMPLES);}
        CUE_SAMPLES
    })
}

#[no_mangle]
pub unsafe extern "C" fn ab_android_population_count(p: *mut Host) -> u32 {
    boundary(0, || unsafe { own(p) }.and_then(|host|host.world.population())
        .map_or(0, |population| population.assigned_rows() as u32))
}

// Every caller must own the live, unique handle and use the Android game worker thread.
unsafe fn own<'a>(p: *mut Host) -> Option<&'a mut Host> {
    let host = unsafe { p.as_mut()? };
    (host.owner == thread::current().id()).then_some(host)
}

#[no_mangle]
pub unsafe extern "C" fn ab_android_destroy(p: *mut Host) {
    boundary((), || {
        if unsafe { own(p) }.is_some() {
            drop(unsafe { Box::from_raw(p) });
        }
    });
}

// Null out queries exact bytes. Non-null buffer points to cap writable bytes; metadata is separate.
#[no_mangle]
pub unsafe extern "C" fn ab_android_atlas(
    p: *mut Host,
    w: *mut u32,
    h: *mut u32,
    out: *mut u8,
    cap: usize,
) -> usize {
    boundary(0, || {
        let Some(host) = (unsafe { own(p) }) else {
            return 0;
        };
        if w.is_null() || h.is_null() || w == h {
            return 0;
        }
        let image = &host.atlas.image;
        let (width, height) = (image.width, image.height);
        let len = image.data.len();
        if width == 0
            || height == 0
            || width > MAX_ATLAS_EDGE
            || height > MAX_ATLAS_EDGE
            || len != width * height * 4
            || len > MAX_ATLAS_BYTES
        {
            return 0;
        }
        unsafe {
            w.write(width as u32);
            h.write(height as u32);
        }
        if !out.is_null() {
            if cap < len {
                return 0;
            }
            unsafe {
                ptr::copy_nonoverlapping(image.data.as_ptr(), out, len);
            }
        }
        len
    })
}

#[no_mangle]
pub unsafe extern "C" fn ab_android_frame(
    p: *mut Host,
    w: u32,
    h: u32,
    floats: *mut f32,
    flags: *mut i32,
    cap: usize,
) -> usize {
    boundary(0, || {
        let Some(host) = (unsafe { own(p) }) else {
            return 0;
        };
        let Some(pane) = pane(w, h) else { return 0 };
        if floats.is_null() || flags.is_null() || !(1..=MAX_QUADS).contains(&cap) {
            return 0;
        }
        let camera = *host.camera(pane);
        let packets = host.ui.frame(&host.world, &host.atlas, camera, pane);
        if packets.len() > cap || packets.iter().any(|q| !matches!(q.flags, 0 | 2)) {
            return 0;
        }
        let f = unsafe { slice::from_raw_parts_mut(floats, cap * 16) };
        let flags = unsafe { slice::from_raw_parts_mut(flags, cap) };
        for ((q, dst), flag) in packets
            .iter()
            .zip(f.chunks_exact_mut(16))
            .zip(flags.iter_mut())
        {
            dst.copy_from_slice(&[
                q.x0, q.y0, q.x1, q.y1, q.u0, q.v0, q.u1, q.v1, q.tr, q.tg, q.tb, q.ta, q.br, q.bg,
                q.bb, q.ba,
            ]);
            *flag = q.flags as i32;
        }
        packets.len()
    })
}

// Return 0 on rejection/outside, 1 on accepted input, 2/3 on HUD pause/run, 4 on a gameplay receipt.
#[no_mangle]
pub unsafe extern "C" fn ab_android_action(
    p: *mut Host,
    w: u32,
    h: u32,
    action: u32,
    x: f32,
    y: f32,
    value: f32,
) -> i32 {
    boundary(0, || {
        let Some(host) = (unsafe { own(p) }) else {
            return 0;
        };
        let Some(pane) = pane(w, h) else { return 0 };
        let side = host.world.side();
        if ![x, y, value].into_iter().all(f32::is_finite) {
            return 0;
        }
        match action {
            0 => i32::from(host.journal.advance(&mut host.world).is_ok()),
            1 => {
                host.camera(pane).pan(side, pane, [x, y]);
                1
            }
            2 => {
                if value <= 0.0 {
                    return 0;
                }
                host.camera(pane).zoom_at(side, pane, [x, y], value);
                1
            }
            3 => {
                let camera = *host.camera(pane);
                match host
                    .ui
                    .tap(&mut host.world, &mut host.journal, camera, pane, [x, y])
                {
                    Ok(Tap::Paused(true)) => 2,
                    Ok(Tap::Paused(false)) => 3,
                    Ok(Tap::Outside) | Err(_) => 0,
                    Ok(Tap::Action(_)|Tap::Stepped) => 4,
                    Ok(_) => 1,
                }
            }
            4 => {
                host.camera = Some(Camera::fit(side, pane));
                1
            }
            5 => {
                host.ui.set_paused(value == 0.0);
                1
            }
            _ => 0,
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actual_single_event_cue_is_bounded_drained_and_mute_discards() {
        let owner=ab_android_create(4507,0,false);
        assert!(!owner.is_null());
        let mut pcm=vec![0.;CUE_SAMPLES];
        unsafe {
            assert_eq!(ab_android_cue(owner,pcm.as_mut_ptr(),pcm.len()),0);
            let edit=Command::Terrain{x:32,y:32,tool:aetherbox::Tool::Raise};
            let host=own(owner).unwrap();
            host.journal.commit(&mut host.world,edit).unwrap();
            assert_eq!(ab_android_cue(owner,pcm.as_mut_ptr(),pcm.len()-1),0);
            assert_eq!(ab_android_cue(owner,pcm.as_mut_ptr(),pcm.len()),CUE_SAMPLES);
            assert!(pcm.iter().any(|x|x.abs()>0.001));
            assert!(pcm.iter().all(|x|x.is_finite()&&x.abs()<=1.));
            assert_eq!(ab_android_cue(owner,pcm.as_mut_ptr(),pcm.len()),0);
            let host=own(owner).unwrap();
            host.journal.commit(&mut host.world,edit).unwrap();
            ab_android_cue(owner,ptr::null_mut(),0);
            assert_eq!(ab_android_cue(owner,pcm.as_mut_ptr(),pcm.len()),0);
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn ecology_candidate_reports_actual_admission_and_survives_cold_reopen() {
        let owner=ab_android_create(4507,0,true);
        assert!(!owner.is_null());
        unsafe {
            let count=ab_android_population_count(owner);
            eprintln!("Ecology seed 4507 Continents 96 x 96: {count} admitted");
            assert!((1..=10_000).contains(&count));
            let host=own(owner).unwrap();
            assert_eq!(host.world.side(),96);
            assert_eq!(host.world.tick(),0);
            assert_eq!(host.world.bestiary().individuals().len(), 0);
            let mut bytes=vec![0;ab_android_save(owner,ptr::null_mut(),0)];
            assert_eq!(ab_android_save(owner,bytes.as_mut_ptr(),bytes.len()),bytes.len());
            let resumed=ab_android_reopen(bytes.as_ptr(),bytes.len());
            assert!(!resumed.is_null());
            assert_eq!(ab_android_population_count(resumed),count);
            assert_eq!(ab_android_population_count(ptr::null_mut()),0);
            ab_android_destroy(resumed);
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn every_android_preset_records_exact_unsigned_seed_and_choice() {
        let seed = u64::MAX;
        assert!(ab_android_create(seed, 6, false).is_null());
        for preset in 0..6 {
            let owner = ab_android_create(seed, preset, false);
            assert!(!owner.is_null());
            unsafe {
                let n = ab_android_save(owner, ptr::null_mut(), 0);
                let mut bytes = vec![0; n];
                assert_eq!(ab_android_save(owner, bytes.as_mut_ptr(), n), n);
                assert_eq!(&bytes[4..12], &seed.to_le_bytes());
                assert_eq!(bytes[14], preset as u8);
                let candidate = ab_android_reopen(bytes.as_ptr(), n);
                assert!(!candidate.is_null());
                ab_android_destroy(candidate);
                ab_android_destroy(owner);
            }
        }
    }

    #[test]
    fn save_reopen_candidate_matches_bytes_and_preserves_original_on_reject() {
        let owner = ab_android_create(4507, 0, false);
        assert!(!owner.is_null());
        unsafe {
            for _ in 0..3 {
                assert_eq!(ab_android_action(owner, 320, 480, 0, 0., 0., 1.), 1);
            }
            let n = ab_android_save(owner, ptr::null_mut(), 0);
            let mut good = vec![0; n];
            assert_eq!(ab_android_save(owner, good.as_mut_ptr(), n), n);
            assert_eq!(&good[..4], b"ABJ1");
            assert_eq!(ab_android_save(owner, good.as_mut_ptr(), n - 1), 0);
            let candidate = ab_android_reopen(good.as_ptr(), n);
            assert!(!candidate.is_null());
            let mut reopened = vec![0; n];
            assert_eq!(ab_android_save(candidate, reopened.as_mut_ptr(), n), n);
            assert_eq!(good, reopened);
            let mut corrupt = good.clone();
            corrupt[n - 1] ^= 1;
            assert!(ab_android_reopen(corrupt.as_ptr(), n).is_null());
            assert!(ab_android_reopen(good.as_ptr(), n - 1).is_null());
            assert_eq!(ab_android_save(owner, reopened.as_mut_ptr(), n), n);
            assert_eq!(good, reopened);
            assert_eq!(ab_android_action(candidate, 320, 480, 0, 0., 0., 1.), 1);
            assert_eq!(ab_android_save(candidate, reopened.as_mut_ptr(), n), n);
            assert_ne!(good, reopened);
            ab_android_destroy(candidate);
            ab_android_destroy(owner);
        }
    }
}
