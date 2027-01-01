// SPDX-License-Identifier: Apache-2.0
//! Trusted in-process C ABI for the Android host; unsafe stays outside the game crate.
use aetherbox::{
    journal::{Command, Journal, Receipt},
    presentation::{Tap, WorldUi},
    living_ambience::{self, AmbienceObservation, LivingAmbience},
    choir_stream::{self, ChoirFrame, ChoirStream},
    observatory, snapshots, soundscape, specimen_gallery,
    studio_species_page::{SpeciesPose, PAGE_SIDE, TEX_SELECTOR},
    trait_cards::{TraitCard, CARD_BYTES},
    studio::StudioAtlas,
    view::Camera,
    Preset, World,
};
use std::{
    cell::RefCell,
    fmt::Write as _,
    panic::{catch_unwind, AssertUnwindSafe},
    ptr, slice,
    rc::{Rc, Weak},
    sync::{Mutex, atomic::{AtomicU64, Ordering}},
    thread::{self, ThreadId},
};

mod landfall;
mod forge;
mod everbloom;
mod field_notes;
mod tracks;
mod shipping;
mod roaming;
mod chart;
mod corruption;
mod kinship;
mod trade_winds;
#[cfg(test)]
mod omnigenesis_tests;
#[cfg(test)]
mod film;
mod census;
fn preset_by_index(index:u32) -> Option<Preset> {
    [Preset::Continents, Preset::Archipelago, Preset::Ring, Preset::BoxWorld,
        Preset::Wasteland, Preset::Custom, Preset::Watershed].get(index as usize).copied()
}

/// Terrain-only preview. No Host, atlas, slot, or random stream is touched.
/// # Safety
/// Output must be aligned, writable, exclusive and hold exactly side² pixels.
#[no_mangle]
pub unsafe extern "C" fn ab_android_preview(seed:u64,index:u32,side:u32,out:*mut u32,cap:usize)->bool {
    boundary(false,||{
        let Some(preset)=preset_by_index(index) else {return false};
        if !matches!(side,64|96|128|256) || out.is_null() || cap!=(side*side) as usize {return false;}
        let cells=aetherbox::terrain::build(seed,preset,side as u16);
        if cells.len()!=cap {return false}
        let target=unsafe {slice::from_raw_parts_mut(out,cap)};
        for (i,(pixel,c)) in target.iter_mut().zip(&cells).enumerate() {
            let rgb: u32 = if c.lava_mu>0 {0xf27444}
                else if c.ice_mu>0 {0xe3f2e9}
                else if c.water_mu>0 {match c.water_mu {
                    0..=120=>0x6fd0c8,121..=470=>0x359ea8,471..=1200=>0x206087,_=>0x163858
                }} else if c.material.is_foundation() {0x898693}
                else if c.vegetation_mu>480 {0x266b4c}
                else if c.vegetation_mu>120 {0x649451}
                else if c.vegetation_mu>0 {0xbbbd6b}
                else {0xe5ca90};
            let shade=if i<side as usize || c.water_mu>0 {0}
                else {((c.elevation_cm-cells[i-side as usize].elevation_cm)/2).clamp(-44,44)};
            let tint=|v:u32|((v&255) as i32 + shade).clamp(0,255) as u32;
            *pixel=0xff000000 | (tint(rgb>>16)<<16) | (tint(rgb>>8)<<8) | tint(rgb);
        }
        true
    })
}
mod paint_gesture;
mod survey_worker;
mod rolling_abi;
#[cfg(test)]
mod siltweave_abi;
#[cfg(test)]
mod frontier_checkpoint_abi;

const MAX_QUADS: usize = 16_384;
const MAX_ATLAS_EDGE: usize = 1024;
const STEP_REPLAY_CEILING: i32 = -1;
const STEP_REFUSED: i32 = -2;
const CHRONICLE_BYTES: usize = 32 * 1024;
const CHRONICLE_TEXT: u32 = 4;
const HISTORY_CSV: u32 = 5;
const LAST_OUTCOME_TEXT: u32 = 6;
const MAX_ATLAS_BYTES: usize = MAX_ATLAS_EDGE * MAX_ATLAS_EDGE * 4;
const CUE_MS: u32 = 360;
const CUE_SAMPLES: usize = CUE_MS as usize * (soundscape::SAMPLE_RATE as usize / 1_000) * 2;

// A single replaceable value-only audition. No gameplay pointer crosses to audio.
static AMBIENCE_SEQUENCE: AtomicU64 = AtomicU64::new(1);
static AMBIENCE: Mutex<Option<(u64, u64, AmbienceObservation)>> = Mutex::new(None);
const AUDITION_BLOCKS: usize = 8;
const AUDITION_SAMPLES: usize = AUDITION_BLOCKS * living_ambience::MAX_FRAMES * 2;

/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
/// The returned ticket is a value, not a borrowed pointer to the World.
#[no_mangle]
pub unsafe extern "C" fn ab_android_ambience_ticket(p: *mut Host) -> u64 {
    boundary(0, || {
        let Some(host) = (unsafe { own(p) }) else { return 0 };
        let obs = living_ambience::observe(&host.world);
        if obs.is_empty() { return 0 }
        let ticket = AMBIENCE_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        if ticket == 0 { return 0 }
        let Ok(mut slot) = AMBIENCE.lock() else { return 0 };
        *slot = Some((ticket, host.world.seed(), obs));
        ticket
    })
}

/// # Safety
/// For an accepted non-null output, `out` must point to one aligned,
/// writable allocation of `cap` initialized `f32` elements, exclusively
/// accessible for the call. This function does not borrow a Host. Treat
/// the buffer as a complete preview only on the exact sample count.
#[no_mangle]
pub unsafe extern "C" fn ab_android_ambience_pcm(ticket:u64, out:*mut f32, cap:usize) -> usize {
    boundary(0, || {
        if ticket == 0 || out.is_null() || cap != AUDITION_SAMPLES { return 0 }
        let entry = {
            let Ok(mut slot) = AMBIENCE.lock() else { return 0 };
            if !matches!(slot.as_ref(), Some((id,_,_)) if *id==ticket) { return 0 }
            slot.take()
        };
        let Some((_,seed,obs)) = entry else { return 0 };
        let mut stream = LivingAmbience::new(seed);
        let buffer = unsafe { slice::from_raw_parts_mut(out, cap) };
        for span in buffer.chunks_exact_mut(living_ambience::MAX_FRAMES * 2) {
            let Ok(pcm) = stream.render(&obs, living_ambience::MAX_FRAMES, true) else { return 0 };
            span.copy_from_slice(&pcm);
        }
        // Fade the last 50 ms to avoid a discontinuity when this short audition ends.
        for (index, pair) in buffer.rchunks_exact_mut(2).take(2400).enumerate() {
            let gain = index as f32 / 2400.0;
            pair[0] *= gain;
            pair[1] *= gain;
        }
        cap
    })
}

const SCORE_SAMPLES: usize = choir_stream::MAX_FRAMES * 2;
const _: () = assert!(choir_stream::SAMPLE_RATE == 48_000 && SCORE_SAMPLES == 8192);
static SCORE_OBSERVATION: Mutex<Option<(u64, u64, ChoirFrame)>> = Mutex::new(None);
thread_local! {
    static SCORE_SYNTH: RefCell<Option<(u64, ChoirStream)>> = const { RefCell::new(None) };
}

/// Owner-thread publication; no world data is accessed by the mixer worker.
///
/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
/// A successful publication copies the observation and retains no Host borrow.
#[no_mangle]
pub unsafe extern "C" fn ab_android_score_observe(p:*mut Host, ticket:u64) -> bool {
    boundary(false, || {
        if ticket==0 { return false; }
        let Some(host)=(unsafe { own(p) }) else { return false };
        let observation=choir_stream::observe(&host.world);
        let Ok(mut latest)=SCORE_OBSERVATION.lock() else { return false };
        *latest=Some((ticket,host.world.seed(),observation));
        true
    })
}

/// The audio worker copies one observation, releases the lock, then synthesizes.
///
/// # Safety
/// For an accepted non-null output, `out` must point to one aligned,
/// writable allocation of `cap` initialized `f32` elements, exclusively
/// accessible for the call. This function does not borrow a Host.
/// Success is required before consuming a complete block; consecutive
/// blocks for one ticket should use the same mixer thread.
#[no_mangle]
pub unsafe extern "C" fn ab_android_score_pcm(ticket:u64, out:*mut f32, cap:usize) -> bool {
    boundary(false, || {
        if ticket==0||out.is_null()||cap!=SCORE_SAMPLES { return false; }
        let (seed,frame)={
            let Ok(latest)=SCORE_OBSERVATION.lock() else { return false };
            let Some((id,seed,frame))=latest.as_ref() else { return false };
            if *id!=ticket { return false; }
            (*seed,*frame)
        };
        SCORE_SYNTH.with(|slot| {
            let mut state=slot.borrow_mut();
            if !matches!(state.as_ref(),Some((id,_)) if *id==ticket) {
                *state=Some((ticket,ChoirStream::new(seed)));
            }
            let Some((_,synth))=state.as_mut() else { return false };
            let buffer=unsafe { slice::from_raw_parts_mut(out,cap) };
            synth.render(&frame,buffer,true).is_ok()
        })
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum InspectionSubject {
    Bestiary(u64),
    Worker(u32),
    Field(u64),
    Exotic(u32),
}

impl InspectionSubject {
    fn label_and_id(self) -> (&'static str, u64) {
        match self {
            Self::Bestiary(id) => ("Specimen", id),
            Self::Worker(id) => ("Worker", u64::from(id)),
            Self::Field(id) => ("Field specimen", id),
            Self::Exotic(id) => ("Exotic", u64::from(id)),
        }
    }
}

// Atlas pixels are a pure function of the seed. A candidate can borrow the
// same immutable art while the current owner is alive, even if validation
// later vetoes installation. No world, Vulkan object or stale pixels are kept.
fn board_atlas(seed: u64) -> Option<Rc<StudioAtlas>> {
    thread_local! {
        static LIVE: RefCell<Vec<(u64, Weak<StudioAtlas>)>> = const { RefCell::new(Vec::new()) };
    }
    LIVE.with(|entries| {
        let mut entries = entries.borrow_mut();
        entries.retain(|(_, atlas)| atlas.strong_count() != 0);
        if let Some((_, atlas)) = entries.iter().find(|(key, _)| *key == seed) {
            return atlas.upgrade();
        }
        let atlas = Rc::new(StudioAtlas::bake(seed).ok()?);
        entries.push((seed, Rc::downgrade(&atlas)));
        Some(atlas)
    })
}

pub struct Host {
    chart: chart::Atlas,
    visits: Vec<field_notes::Visit>,
    pantheon: aetherbox::pantheon::Pantheon,
    owner: ThreadId,
    world: World,
    atlas: Rc<StudioAtlas>,
    ui: WorldUi,
    journal: Journal,
    camera: Option<Camera>,
    following: Option<InspectionSubject>,
    roaming: Option<roaming::Roaming>,
    inspected: Option<[u16; 2]>,
    selected_creature: Option<u64>,
    auxiliary_watch: Option<InspectionSubject>,
    prepared_export: Vec<u8>,
    prepared_checkpoint: Vec<u8>,
    paint_gesture: Option<paint_gesture::Gesture>,
    passive_pan: Option<PassivePan>,
}

fn boundary<T>(fallback: T, body: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or(fallback)
}

/// A presentation-only drag that starts only when the selected action is not
/// a brush tool. It never invokes a player action or writes a journal record.
struct PassivePan {
    previous: [f32; 2],
    camera: Camera,
    pane: [u16; 2],
}

impl Host {
    fn cancel_touch_drag(&mut self) {
        self.paint_gesture = None;
        self.passive_pan = None;
    }

    fn camera(&mut self, pane: [u16; 2]) -> &mut Camera {
        let side = self.world.side();
        let camera = self.camera.get_or_insert_with(|| Camera::explore(side, pane));
        camera.resize(side, pane);
        camera
    }
}

fn pane(w: u32, h: u32) -> Option<[u16; 2]> {
    ((1..=2048).contains(&w) && (1..=2048).contains(&h)).then_some([w as u16, h as u16])
}

#[no_mangle]
pub extern "C" fn ab_android_create(seed: u64, preset: u32, ecology: bool) -> *mut Host {
    ab_android_create_sized(seed, preset, ecology, if ecology { 96 } else { 64 })
}

const RULESET_V020_FLAG: u32 = 1 << 8;
const FRONTIER_FLAG: u32 = 1 << 10;
const EVERBLOOM_FLAG: u32 = 1 << 12;
const EVERBLOOM_START: u32 = EVERBLOOM_FLAG | 0x800 | FRONTIER_FLAG | RULESET_V020_FLAG | 9;

#[no_mangle]
pub extern "C" fn ab_android_create_sized(
    seed: u64, preset: u32, ecology: bool, side: u32,
) -> *mut Host {
    boundary(ptr::null_mut(), || {
        if (10..=16).contains(&(preset & 255)) {
            if ecology {return ptr::null_mut();}
            let Some((world,journal)) = forge::prepare(seed,preset,side) else {return ptr::null_mut()};
            let Some(atlas) = board_atlas(seed) else {return ptr::null_mut()};
            return Box::into_raw(Box::new(Host {
                chart: chart::Atlas::default(), visits: Vec::new(), pantheon: Default::default(),
                owner: thread::current().id(), world, journal, atlas, ui: WorldUi::compact(),
                camera: None, following: None, roaming: None, inspected: None,
                selected_creature: None, auxiliary_watch: None, prepared_export: Vec::new(),
                prepared_checkpoint: Vec::new(), paint_gesture: None, passive_pan: None,
            }));
        }
        let ruleset = if (preset & RULESET_V020_FLAG) != 0 {
            aetherbox::Ruleset::V020
        } else {
            aetherbox::Ruleset::V010
        };
        // Selectors 6–8 are the old Android starters. Selector 9 maps to
        // ABJ preset 6. The optional landfall bit only adds ordinary commands.
        // Only the picker knows this bit. The journal contains the garden
        // commands, so loading never needs to run the founding logic again.
        let hereditary = preset & 0x2000 != 0;
        let integration = preset & 0x4000 != 0;
        if (integration && !hereditary) || (hereditary && preset & FRONTIER_FLAG == 0) {
            return ptr::null_mut();
        }
        let preset = preset & !0x6000;
        let gardens = preset & EVERBLOOM_FLAG != 0;
        if gardens && (preset != EVERBLOOM_START || ecology) {
            return ptr::null_mut();
        }
        let preset = preset & !EVERBLOOM_FLAG;
        let frontier = preset & FRONTIER_FLAG != 0;
        if frontier && ruleset != aetherbox::Ruleset::V020 {return ptr::null_mut();}
        let peaceful=preset & 0x800 != 0;
        if peaceful && !frontier {return ptr::null_mut();}
        let preset=preset & !(FRONTIER_FLAG|0x800);
        let landfall = preset == (0x200 | RULESET_V020_FLAG | 9)
            || (frontier && (0x300..=0x305).contains(&preset));
        if landfall && ecology { return ptr::null_mut(); }
        let raw_preset = if landfall { preset & 255 } else { preset & !RULESET_V020_FLAG };
        // App-private picker shortcuts, never Preset or portable ABJ codes.
        if (6..=8).contains(&raw_preset) {
            use aetherbox::{harbor_pact,three_hearths,wildsong};
            if ecology || ruleset != aetherbox::Ruleset::V010 { return ptr::null_mut(); }
            let candidate=match raw_preset {
                6 if seed==harbor_pact::SEED && side==u32::from(harbor_pact::SIDE) => harbor_pact::prepare().ok(),
                7 if seed==wildsong::SEED && side==u32::from(wildsong::SIDE) => wildsong::prepare().ok(),
                8 if seed==three_hearths::SEED && side==u32::from(three_hearths::SIDE) => three_hearths::prepare().ok(),
                _=>None,
            };
            let Some((journal,mut world))=candidate else {return ptr::null_mut();};
            let Some(atlas)=board_atlas(world.seed()) else { return ptr::null_mut(); };
            let _=world.take_sound_events();
            let mut ui=WorldUi::compact();
            ui.set_paused(true);
            return Box::into_raw(Box::new(Host {
                chart: chart::Atlas::default(),
                visits: Vec::new(),
                pantheon: Default::default(),
                owner:thread::current().id(), world, atlas, ui, journal, camera:None, following:None, roaming:None, inspected:None,
                selected_creature:None,auxiliary_watch:None,prepared_export:Vec::new(),prepared_checkpoint:Vec::new(),paint_gesture:None,passive_pan:None,
            }));
        }
        let Some(preset) = preset_by_index(if raw_preset == 9 {6} else {raw_preset})
            else {return ptr::null_mut()};
        let side = match side { 64 | 96 | 128 => side as u16, 256 if frontier=>256, _ => return ptr::null_mut() };
        let Ok(mut world) = (if hereditary {
            World::new_dominion(seed, preset, side, peaceful, !integration)
        } else if peaceful { World::new_peaceful_frontier(seed,preset,side) }
                            else if frontier { World::new_frontier(seed,preset,side) }
            else { World::new_with_ruleset(seed, preset, side, ruleset) }) else {
            return ptr::null_mut();
        };
        let Some(atlas) = board_atlas(seed) else {
            return ptr::null_mut();
        };
        let Ok(mut journal) = (if hereditary {
            Journal::new_dominion(seed, preset, side, peaceful, !integration)
        } else if peaceful { Journal::new_peaceful_frontier(seed,preset,side) }
                              else if frontier { Journal::new_frontier(seed,preset,side) }
            else { Journal::new_with_ruleset(seed, preset, side, ruleset) }) else {
            return ptr::null_mut();
        };
        if gardens {
            if !everbloom::settle(&mut world, &mut journal) {
                return ptr::null_mut();
            }
            let _ = world.take_sound_events();
        } else if landfall {
            if !landfall::settle(&mut world,&mut journal) {return ptr::null_mut();}
            let _=world.take_sound_events();
        }
        if ecology && !matches!(
            journal.commit(&mut world, Command::Populate { requested: 10_000 }),
            Ok(Receipt::Populated(admitted)) if admitted > 0
        ) {
            return ptr::null_mut();
        }
        Box::into_raw(Box::new(Host {
            chart: chart::Atlas::default(),
            visits: Vec::new(),
            pantheon: Default::default(),
            owner: thread::current().id(),
            world,
            atlas,
            ui: WorldUi::compact(),
            journal,
            camera: None, following: None, roaming: None,
            inspected: None,
            selected_creature: None,
            auxiliary_watch: None,
            prepared_export: Vec::new(),
            prepared_checkpoint: Vec::new(), paint_gesture: None, passive_pan: None,
        }))
    })
}

// Load is side-effect-free for an existing host. The caller may stage the
// candidate's atlas, then swap handles only after the complete replay succeeds.
/// # Safety
/// For a non-null input of accepted length, `data` must point to `len`
/// initialized, readable bytes in one allocation, with no mutation during
/// the call. The returned non-null handle is owned by the caller and must
/// be used and destroyed only on the thread that called this function.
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
        let Some(atlas) = board_atlas(world.seed()) else {
            return ptr::null_mut();
        };
        Box::into_raw(Box::new(Host {
            chart: chart::Atlas::default(),
            visits: Vec::new(),
            pantheon: Default::default(),
            owner: thread::current().id(),
            world,
            atlas,
            ui: WorldUi::compact(),
            journal,
            camera: None, following: None, roaming: None,
            inspected: None,
            selected_creature: None,
            auxiliary_watch: None,
            prepared_export: Vec::new(),
            prepared_checkpoint: Vec::new(), paint_gesture: None, passive_pan: None,
        }))
    })
}

// Transport bounds only. The game checks the native frame and all sections.
// The larger allowance is exclusive to a Frontier journal paired with AFP1.
const MAX_ACP1: usize = 12 + 36 * aetherbox::industry::RECEIPT_BYTES
    + aetherbox::checkpoint_sections::MAX_ENVELOPE_BYTES;
const MAX_AFP1: usize = 32 * 1024 * 1024;

fn checkpoint_body_matches(frontier: bool, body: &[u8]) -> bool {
    let (magic, limit) = if frontier { (b"AFP1", MAX_AFP1) } else { (b"ACP1", MAX_ACP1) };
    (12..=limit).contains(&body.len()) && body.starts_with(magic)
}

// This JNI lane is reachable only after app-private storage authenticated
// the precise ABJ/cache pair. SAF/import continues using ab_android_reopen.
/// # Safety
/// For accepted non-null inputs, both `journal` and `payload` must point
/// to initialized readable allocations spanning their respective lengths,
/// without mutation for the call. Supply only the app-private cache
/// payload already authenticated and bound to that journal, not arbitrary
/// imported bytes. A returned non-null handle is owned by the caller and
/// must be used and destroyed on the thread that called this function.
#[no_mangle]
pub unsafe extern "C" fn ab_android_reopen_local(
    journal: *const u8, journal_len: usize, payload: *const u8, payload_len: usize,
) -> *mut Host {
    boundary(ptr::null_mut(), || {
        if journal.is_null() || payload.is_null()
            || !(32..=aetherbox::journal::MAX_BYTES).contains(&journal_len)
            || !(12..=MAX_AFP1).contains(&payload_len)
        { return ptr::null_mut(); }
        let journal_bytes = unsafe { slice::from_raw_parts(journal, journal_len) };
        let frontier = match &journal_bytes[..4] {
            b"ABJF" => true,
            b"ABJ1" | b"ABJ2" if payload_len <= MAX_ACP1 => false,
            _ => return ptr::null_mut(),
        };
        let payload = unsafe { slice::from_raw_parts(payload, payload_len) };
        if !checkpoint_body_matches(frontier, payload) { return ptr::null_mut(); }
        let Ok((journal, world)) = aetherbox::local_checkpoint_payload::reopen_local_payload(
            journal_bytes, payload, |j, p| j == journal_bytes && p == payload
        ) else { return ptr::null_mut(); };
        if world.is_frontier() != frontier || journal.encode() != journal_bytes {
            return ptr::null_mut();
        }
        restored_host(journal,world)
    })
}

fn restored_host(journal: Journal, world: World) -> *mut Host {
    let Some(atlas) = board_atlas(world.seed()) else { return ptr::null_mut(); };
    Box::into_raw(Box::new(Host {
        chart: chart::Atlas::default(),
        visits: Vec::new(),
        pantheon: Default::default(),
        owner: thread::current().id(), world, atlas, ui: WorldUi::compact(), journal,
        camera: None, following: None, roaming: None, inspected: None, selected_creature: None, auxiliary_watch: None, prepared_export: Vec::new(),
        prepared_checkpoint: Vec::new(), paint_gesture: None, passive_pan: None,
    }))
}

/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
/// The returned length is a value; it does not borrow the prepared bytes.
#[no_mangle]
pub unsafe extern "C" fn ab_android_prepare_checkpoint(p: *mut Host) -> usize {
    boundary(0, || {
        let Some(host) = (unsafe { own(p) }) else { return 0; };
        // A failing preparation must not leave a prior tick available to take.
        host.prepared_checkpoint = Vec::new();
        let Ok(body) = aetherbox::local_checkpoint_payload::capture_local_payload(
            &host.world, &host.journal
        ) else { return 0; };
        if !checkpoint_body_matches(host.world.is_frontier(), &body) { return 0; }
        host.prepared_checkpoint = body;
        host.prepared_checkpoint.len()
    })
}

/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
/// A non-null `out` must be aligned and writable for `cap` bytes in one
/// allocation, with exclusive access for the call. It may not alias Host storage.
/// A successful copy consumes the prepared snapshot.
#[no_mangle]
pub unsafe extern "C" fn ab_android_take_checkpoint(p: *mut Host, out: *mut u8, cap: usize) -> usize {
    boundary(0, || {
        let Some(host) = (unsafe { own(p) }) else { return 0; };
        if out.is_null() || cap != host.prepared_checkpoint.len() || cap == 0 { return 0; }
        unsafe { ptr::copy_nonoverlapping(host.prepared_checkpoint.as_ptr(), out, cap); }
        host.prepared_checkpoint = Vec::new();
        cap
    })
}

/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
/// A non-null `out` must be aligned and writable for `cap` bytes in one
/// allocation, with exclusive access for the call. It may not alias Host storage.
/// A null output queries the size without writing to any buffer.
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
/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
/// A non-null `out` must be aligned and writable for `cap` `f32` elements in one
/// allocation, with exclusive access for the call. It may not alias Host storage.
/// A null output intentionally discards queued sound events.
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

/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
#[no_mangle]
pub unsafe extern "C" fn ab_android_population_count(p: *mut Host) -> u32 {
    boundary(0, || unsafe { own(p) }.and_then(|host|host.world.population())
        .map_or(0, |population| population.assigned_rows() as u32))
}

/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
#[no_mangle]
pub unsafe extern "C" fn ab_android_tick(p: *mut Host) -> u64 {
    boundary(0, || unsafe { own(p) }.map_or(0, |host| host.world.tick()))
}

fn rehearsal() -> Option<[u32; 4]> {
    use aetherbox::Tool;
    let seed = 4507;
    let preset = Preset::Continents;
    let side = 32;
    let mut world = World::new(seed, preset, side).ok()?;
    let mut journal = Journal::new(seed, preset, side).ok()?;
    let mut receipts = 0;
    for tool in [Tool::Raise, Tool::Rain, Tool::Lower] {
        if journal.commit(&mut world, Command::Terrain { x: 16, y: 16, tool }).is_ok() {
            receipts += 1;
        }
        journal.advance(&mut world).ok()?;
        journal.advance(&mut world).ok()?;
    }
    let encoded = journal.encode();
    let (reopened_journal, reopened_world) = Journal::reopen(&encoded).ok()?;
    let exact = reopened_journal.encode() == encoded &&
        world.canonical_bytes().ok()? == reopened_world.canonical_bytes().ok()?;
    Some([world.tick() as u32, receipts, exact.into(), 3])
}

// Runs with no active world handle, surface, playback or storage path.
/// # Safety
/// For non-null output and `cap >= 4`, `out` must be aligned and
/// writable for at least four `u32` elements in one allocation, with
/// exclusive access for the call. Exactly four values are written on success.
#[no_mangle]
pub unsafe extern "C" fn ab_android_rehearse(out: *mut u32, cap: usize) -> bool {
    boundary(false, || {
        if out.is_null() || cap < 4 { return false; }
        let Some(results) = rehearsal() else { return false };
        unsafe { ptr::copy_nonoverlapping(results.as_ptr(), out, results.len()); }
        true
    })
}

// Export bytes are prepared once on the game worker, then consumed by JNI.
/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
/// The return value is a byte count, not a borrowed view of the export.
#[no_mangle]
pub unsafe extern "C" fn ab_android_prepare_export(p: *mut Host, kind: u32) -> usize {
    boundary(0, || {
        let Some(host) = (unsafe { own(p) }) else { return 0 };
        host.prepared_export = match kind {
            0 => snapshots::map_png(&host.world, &host.atlas, 512).ok(),
            1 => host.selected_creature.and_then(|id|snapshots::creature_png(&host.world,id,128).ok()),
            2 => host.selected_creature.and_then(|id| {
                let creature=host.world.bestiary().get(id)?;
                let card=TraitCard::from_blueprint(&creature.organism().blueprint).ok()?;
                Some(card.export_eth1().to_vec())
            }),
            CHRONICLE_TEXT => {
                let history = observatory::chronicle(&host.world);
                let body = if history.is_empty() { "No events recorded yet." } else { &history };
                let text = format!("Seed {}  |  Snapshot tick {}\nReplay ticks remaining: {}\n\n{}",
                    host.world.seed(), host.world.tick(), host.journal.replay_ticks_remaining(), body);
                (text.len() <= CHRONICLE_BYTES).then(|| text.into_bytes())
            }
            7 => Some(host.world.chronicle_for_journal(&host.journal).into_bytes()),
            8 => Some(host.directory().into_bytes()),
            9 => kinship::snapshot(host),
            10 => trade_winds::snapshot(&host.world),
            11 => Some(census::summary(&host.world).into_bytes()),
            12 => Some(host.pantheon.account(&host.world).into_bytes()),
            13 => Some(host.pantheon.speakers(&host.world).into_bytes()),
            15 => Some(host.field_notes()),
            16 => chart::snapshot(host),
            17 => Some(host.chart.lens(&host.world, &host.ui)),
            18 => chart::biomes(&host.world),
            19 => corruption::observe(&host.world),
            20 => chart::religions(host),
            21 => chart::ecology(&host.world),
            14 => {
                let w=&host.world;
                let mut text=String::new();
                for h in aetherbox::renown::roll(w,48) {
                    if h.worker==0 || h.worker>16_777_215 {continue;}
                    let entry=h.describe(w);
                    let Some((name,reason))=entry.split_once(" · ") else{continue};
                    let row=format!("{}|{name}|{reason}\n",h.worker);
                    if text.len()+row.len()>30*1024{break;}
                    text.push_str(&row);
                }
                Some(text.into_bytes())
            }
            HISTORY_CSV => observatory::chronicle_csv(&host.world, CHRONICLE_BYTES)
                .ok().map(String::into_bytes),
            LAST_OUTCOME_TEXT => host.ui.last_outcome().map(|o| {
                let prefix = if o.accepted { "OK: " } else { "REJECTED: " };
                format!("{prefix}{}", o.summary).into_bytes()
            }),
            _ => None,
        }.filter(|bytes| !bytes.is_empty() && bytes.len()<=snapshots::MAX_PNG_BYTES)
         .unwrap_or_default();
        host.prepared_export.len()
    })
}

/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
/// A non-null `out` must be aligned and writable for `cap` bytes in one
/// allocation, with exclusive access for the call. It may not alias Host storage.
/// The prepared export is consumed even if the copy is rejected.
#[no_mangle]
pub unsafe extern "C" fn ab_android_take_export(p: *mut Host, out: *mut u8, cap: usize) -> usize {
    boundary(0, || {
        let Some(host) = (unsafe { own(p) }) else { return 0 };
        let data=std::mem::take(&mut host.prepared_export);
        if out.is_null()||data.len()>cap||data.is_empty(){return 0;}
        unsafe {ptr::copy_nonoverlapping(data.as_ptr(),out,data.len());}
        data.len()
    })
}

fn inspected_token(tile: [u16; 2]) -> u32 {
    // Coordinates never exceed 255. Zero remains reserved for no inspection.
    1 + (u32::from(tile[0])<<16) + u32::from(tile[1])
}

fn set_inspection(host: &mut Host, x: u16, y: u16) {
    host.inspected = Some([x, y]);
    host.auxiliary_watch = None;
    let world = &host.world;
    let mut standard = world.bestiary().individuals().filter(|c| c.x == x && c.y == y && c.health > 0);
    let (first, second) = (standard.next(), standard.next());
    host.selected_creature = match (first, second) {
        (Some(only), None) => Some(only.id),
        _ => None,
    };
    // Preserve the existing standard specimen/export selection. Only when no
    // standard specimen was hit, try one unambiguous non-standard actor.
    if first.is_some() {
        return;
    }
    let workers = world.civilizations().workers().iter()
        .filter(|w| w.x == x && w.y == y && w.hp > 0)
        .map(|w| InspectionSubject::Worker(w.id));
    let field = world.field().into_iter().flat_map(|f| f.individuals())
        .filter(|f| f.tile() == (x, y) && f.health() > 0)
        .map(|f| InspectionSubject::Field(f.id()));
    let exotics = world.exotics().into_iter().flat_map(|e| e.individuals())
        .filter(|e| e.x == x && e.y == y && e.health > 0)
        .map(|e| InspectionSubject::Exotic(e.id));
    let mut candidates = workers.chain(field).chain(exotics);
    if let (Some(only), None) = (candidates.next(), candidates.next()) {
        host.auxiliary_watch = Some(only);
    }
}

const INSPECTION_CAPACITY: usize = 4096;

fn proposed_job(action: usize) -> Option<aetherbox::civilizations::Job> {
    use aetherbox::civilizations::Job;
    [Job::Forage, Job::Fell, Job::Quarry, Job::Patrol, Job::Rest].get(action).copied()
}

fn append_worker(
    out: &mut String,
    civ: &aetherbox::civilizations::Civilizations,
    worker: &aetherbox::civilizations::Worker,
    v020: bool,
) {
    let brain = civ.neural_snapshot(worker.id);
    let intent = brain.as_ref().and_then(|b| b.proposed_action).and_then(proposed_job);
    if v020 {
        let culture = civ
            .towns()
            .iter()
            .find(|t| t.id == worker.town)
            .map_or(aetherbox::civilizations::Culture::Dawnfolk, |t| t.culture);
        let name = aetherbox::civilizations::worker_name(worker.id, culture);
        let _ = write!(out,
            "\nWorker #{} · {name} · Town #{}\nHealth: {}  ·  Actual job: {:?}\n",
            worker.id, worker.town, worker.hp, worker.job);
    } else {
        let _ = write!(out,
            "\nWorker #{} · Town #{}\nHealth: {}  ·  Actual job: {:?}\n",
            worker.id, worker.town, worker.hp, worker.job);
    }
    if civ.is_frontier() {
        use aetherbox::civilizations::{CivicRole,Job};
        if let Some(home)=civ.address(worker.id) {
            let (present,beds)=civ.occupancy(home.town,home.ordinal).unwrap_or_default();
            let _=writeln!(out,"Home {} · {}, {} · {present}/{beds} beds assigned",home.ordinal,home.tile.0,home.tile.1);
        }
        if let Some(migrant)=civ.expeditions().find(|m|m.worker_id==worker.id){
            let _=writeln!(out,"Settler · {:?} · site {}, {} · charter #{}",migrant.phase,migrant.destination.0,migrant.destination.1,migrant.lease_id);
        }else if let Some((target,commander))=civ.campaign_role(worker.id) {
            if let Some(army)=civ.campaigns().iter().find(|a|a.roster.contains(&worker.id)){
                let role=if commander{"Standard bearer"}else{"Soldier"};
                let _=writeln!(out,"{role} · {:?} · Town #{target} ({}, {})\n{} · ordered by #{}\n{} of {} mustered · {} provisions",army.phase,
                    army.objective.0,army.objective.1,army.cause.label(),army.ruler,army.roster.len(),army.mustered,army.food);
            }
        } else if let Some(task)=civ.task(worker.id){
            let reason=match task.role{
                CivicRole::Deliver=>"Returning supplies to storage",
                CivicRole::Build=>"Completing a paid building",
                CivicRole::Tend=>"Tending the town’s fields",
                CivicRole::Rest=>"Resting",
                CivicRole::Gather=>match task.job{
                    Job::Fell=>"Cutting timber",
                    Job::Quarry=>"Quarrying stone",
                    Job::Forage=>"Gathering food",
                    Job::Patrol=>"Watching the border",
                    Job::Rest=>"Resting",
                }
            };
            let _=writeln!(out,"{reason} · heading to {}, {}",task.target.0,task.target.1);
            if let Some((wood,stone))=civ.build_load(worker.id){
                let _=writeln!(out,"Carrying {wood} timber and {stone} stone");
            }else if task.units>0 {
                let cargo=match task.job{Job::Fell=>"timber",Job::Quarry=>"stone",_=>"food"};
                let _=writeln!(out,"Carrying {} {cargo}",task.units);
            }
        }
    }
    if let Some(intent) = intent {
        let _ = writeln!(out, "CORTEX proposed intent: {intent:?}");
    } else {
        let _ = writeln!(out, "CORTEX proposed intent: unavailable");
    }
    if let Some(brain) = brain {
        let _ = writeln!(out, "Memory records: {}", brain.memory_total_records);
    }
    // Only typed native episode records are considered. A generic fallback
    // or a nearby current hazard is not evidence that this worker remembers it.
    if let Some(event) = civ.environment_memories(worker.id).max_by_key(|e| e.tick) {
        let _ = writeln!(out,"Latest remembered incident: {} at {}, {} (tick {})",
            event.kind.label(),event.x,event.y,event.tick);
    } else {
        let _ = writeln!(out,"Latest remembered incident: none");
    }
}

/// Host-side proof gate; does not modify the world or its journal.
///
/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
#[no_mangle]
pub unsafe extern "C" fn ab_android_scene_ready(p:*mut Host, ready:bool) {
    boundary((), || {
        if let Some(host) = unsafe { own(p) } {
            host.ui.set_scene_page_ready(ready);
        }
    });
}

fn workshop_status(blocker: aetherbox::industry::IndustryBlock) -> &'static str {
    use aetherbox::industry::IndustryBlock::*;
    match blocker {
        UnknownTown => "Town is not active",
        StaleTick => "Waiting for the next workshop check",
        Hungry => "Settlement is hungry",
        AdverseSite => "Nearby ground is unsafe or flooded",
        NoWorkFloor => "Not enough workable land",
        MissingMineralFace => "Needs an exposed mineral face",
        MissingDryHeat => "Needs dry, warm ground",
        InsufficientStores => "Not enough supplies",
        DebitRefused => "Supplies could not be reserved",
        DuplicateOrOutOfOrderReceipt => "Workshop state not ready",
    }
}

#[cfg(test)]
fn inspection(world:&World, x:u16, y:u16) -> Option<String> {
    inspection_subject(world,x,y,None)
}

fn inspection_subject(world:&World, anchor_x:u16, anchor_y:u16, watched:Option<InspectionSubject>) -> Option<String> {
    use InspectionSubject::*;
    let civ = world.civilizations();
    let creature = match watched {
        Some(Bestiary(id)) => world.bestiary().get(id).filter(|c| c.health > 0),
        _ => None,
    };
    let worker = match watched {
        Some(Worker(id)) => civ.workers().iter().find(|w| w.id == id && w.hp > 0),
        _ => None,
    };
    let field = match watched {
        Some(Field(id)) => world.field().and_then(|f| f.get(id)).filter(|f| f.health() > 0),
        _ => None,
    };
    let exotic = match watched {
        Some(Exotic(id)) => world.exotics().and_then(|e| e.get(id)).filter(|e| e.health > 0),
        _ => None,
    };
    let resolved = creature.map(|c| (c.x, c.y))
        .or_else(|| worker.map(|w| (w.x, w.y)))
        .or_else(|| field.map(|f| f.tile()))
        .or_else(|| exotic.map(|e| (e.x, e.y)));
    let (x, y) = resolved.unwrap_or((anchor_x, anchor_y));
    let cell=world.cell(x,y)?;
    let mut out=String::with_capacity(1024);
    let _=writeln!(out,"Tile {x}, {y} · Snapshot tick {}",world.tick());
    if let Some(subject)=watched {
        let (label, id) = subject.label_and_id();
        let tracking = match subject { Bestiary(_) => "specimen", _ => label };
        if resolved.is_some() {
            let _=writeln!(out,"Tracking {tracking} #{id} · original selection {anchor_x}, {anchor_y}");
        } else {
            let _=writeln!(out,"{label} #{id} is no longer present · showing original tile");
        }
    }

    let field = field.or_else(|| {
        if watched.is_some() { return None; }
        world.field().and_then(|f| f.individuals()
            .filter(|a| a.tile()==(x,y)&&a.health()>0).min_by_key(|a|a.id()))
    });
    if let Some(actor) = field {
        let organism=actor.organism();
        let _=write!(out,"\nField specimen · {:?} #{}\nAge: {} ticks  ·  Health: {}\nMotion: {:?}  ·  Gait family: {:?}\n",
            actor.entry(),actor.id(),actor.age_ticks(),actor.health(),actor.motion(),organism.locomotion);
    }

    let exotic = exotic.or_else(|| {
        if watched.is_some() { return None; }
        world.exotics().and_then(|e| e.individuals()
            .filter(|a| a.x==x&&a.y==y&&a.health>0).min_by_key(|a|a.id))
    });
    if let Some(exotic) = exotic {
        let organism=exotic.organism();
        let _=write!(out,"\nExotic · {} #{}\nAge: {} ticks  ·  Health: {}  ·  Energy: {}\nLife stage: {:?}  ·  Gait family: {:?}\n",
            exotic.recipe.label(),exotic.id,exotic.age_ticks,exotic.health,exotic.energy,
            organism.blueprint.stage,organism.locomotion);
    }
    let colony = if watched.is_none() {
        world.population().and_then(|p|p.region_actors((x/16) as u8,(y/16) as u8))
            .and_then(|rows|rows.filter(|a|a.x==x&&a.y==y&&a.health>0).min_by_key(|a|a.id))
    } else { None };
    if let Some(actor) = colony {
        let _=write!(out,"\nColony · {} #{}\nAge: {} ticks  ·  Health: {}  ·  Energy: {}\n",
            actor.kind.label(),actor.id,actor.age_ticks,actor.health,actor.energy);
    }
    let shown = if watched.is_some() {
        creature
    } else {
        world.bestiary().individuals().filter(|a|a.x==x&&a.y==y&&a.health>0).min_by_key(|a|a.id)
    };
    if let Some(creature)=shown {
        let organism=creature.organism();
        let _=write!(out,"\nBestiary · {} #{}\nAge: {} ticks  ·  Health: {}  ·  Energy: {}\nLife stage: {:?}  ·  Gait family: {:?}\nDiet: {:?}  ·  Legs: {}\n",
            creature.kind.label(),creature.id,creature.age_ticks,creature.health,creature.energy,
            organism.blueprint.stage,organism.locomotion,organism.diet,organism.leg_count);
        tracks::describe(world,creature,&mut out);
    }
    let owned = civ.owner_at(x, y);
    if world.is_frontier() {
        shipping::describe(world, (x, y), owned, worker.map(|w| w.id), &mut out);
    }
    // Inspect the founding tile separately from the surrounding territory.
    // A nearby town may now claim the land where a different hall stood.
    if let Some(site) = civ.towns().iter().find(|t| (t.x, t.y) == (x, y)) {
        if civ.population(site.id) == 0 {
            let name = world.town_name(site.id).unwrap_or_else(|| format!("#{}", site.id));
            let _ = writeln!(out, "\nVacant town site · {name}");
            if let Some(owner) = owned.and_then(|id| world.town_name(id)) {
                let _ = writeln!(out, "Current territory · {owner}");
            }
        }
        if world.is_frontier() {
            let inhabited = civ.towns().iter().filter(|t| civ.population(t.id) > 0).count();
            let vacant = civ.towns().len() - inhabited;
            let _ = writeln!(out, "Town sites worldwide · {inhabited} inhabited · {vacant} vacant");
        }
    }
    if let Some(town) = civ.towns().iter().filter(|t| t.residents > 0)
        .find(|t| Some(t.id) == owned || (t.x == x && t.y == y))
    {
        let v020 = world.ruleset() == aetherbox::Ruleset::V020;
        let workshop_tier = world.industry().tier(town.id);
        let tier = workshop_tier.title(town.culture);
        if v020 {
            let stage = civ
                .town_stage(town.id, workshop_tier)
                .map_or("Camp", |s| s.label());
            let (hw, hs) = town.culture.house_recipe_for(town.houses);
            let fort_label = if civ.is_fortified(town.id) {
                format!("Fortified (HP {}/{})", civ.fort_hp(town.id), aetherbox::civilizations::FORT_MAX_HP)
            } else {
                "Unfortified".into()
            };
            let _=write!(out,"\nTown {:?} #{} · {stage}\nResidents: {}  ·  Houses: {} (next: {hw}w/{hs}s)\nReserves: food {}, wood {}, stone {}\nWorkshop: {}  ·  Hunger: {} ticks\nDefense: {fort_label}\n",
                town.culture,town.id,civ.population(town.id),civ.house_count(town.id),town.food,town.wood,town.stone,tier,town.hungry_ticks);
            if world.is_frontier() {
                let mut count=[0usize;aetherbox::lineage::Lineage::ALL.len()];
                for a in civ.workers().iter().filter(|a|a.town==town.id && a.hp>0) {
                    if let Some(kind)=world.lineage(a.id) { count[kind as usize]+=1; }
                }
                let peoples=aetherbox::lineage::Lineage::ALL.into_iter().zip(count)
                    .filter(|(_,n)|*n!=0).map(|(kind,n)|format!("{} {n}",kind.name()))
                    .collect::<Vec<_>>().join("  ·  ");
                if !peoples.is_empty(){let _=writeln!(out,"{peoples}");}
                if let Some(fair) = aetherbox::presentation::harvest::at(world, town.id) {
                    let _ = writeln!(out, "{}", fair.caption(world));
                }
                let capital=world.capital_of(town.id);
                let seats=world.realm_size(town.id);
                if seats>1 {
                    let name=world.town_name(capital).unwrap_or_else(||format!("#{capital}"));
                    let _=writeln!(out,"Kingdom of {name} · {seats} towns");
                }
                if let Some(lord)=world.protector_of(town.id){
                    let _=writeln!(out,"Hall held by town #{lord}");
                }
                for army in civ.campaigns().iter().filter(|a|a.origin==town.id || a.target==town.id) {
                    let _=writeln!(out,"#{from} → #{to} · {reason} · {phase:?}\nOrdered by #{ruler} · {n} soldiers · {food} provisions",
                        from=army.origin,to=army.target,reason=army.cause.label(),phase=army.phase,
                        ruler=army.ruler,n=army.roster.len(),food=army.food);
                }
            }
            if let Some(leader) = civ.leader(town.id) {
                let lname = aetherbox::civilizations::worker_name(leader.worker_id, town.culture);
                let tenure = world.tick().saturating_sub(leader.since_tick);
                let _=writeln!(out,"Leader: {lname} (#{}) · {tenure} ticks", leader.worker_id);
            }
            if let Some(site) = civ.construction(town.id) {
                let _=writeln!(out,"Building house #{}: {} ({}/{}) · paid {}w/{}s",
                    site.target_houses, site.stage().label(), site.progress, site.required, site.wood_paid, site.stone_paid);
            }
            let recent_decisions: Vec<_> = civ.leader_decisions(town.id).rev().take(3).collect();
            if !recent_decisions.is_empty() {
                let _=writeln!(out,"Decisions:");
                for d in recent_decisions {
                    let _=writeln!(out,"  tick {} · {} (actor #{})", d.tick, d.kind.label(), d.actor_id);
                }
            }
            // Leave room for the selected resident, equipment and terrain.
            // Long lists used to make the entire 4 KiB JNI report disappear.
            let mut omitted=0usize;
            for other in civ.towns().iter().filter(|t| t.id != town.id && t.residents > 0) {
                if world.is_frontier() && out.len()>1800 {omitted+=1; continue;}
                if let Some(rel) = civ.relation(town.id, other.id) {
                    let cause = civ.dispute_cause(town.id, other.id)
                        .map_or(String::new(), |c| format!(" ({})", c.label()));
                    let accord = civ.accord(town.id, other.id)
                        .map(|a| format!("{a:?}")).unwrap_or_default();
                    let _=writeln!(out,"Relation #{}: {rel:?}{cause} · {accord}", other.id);
                }
            }
            if omitted!=0 {let _=writeln!(out,"{omitted} more towns outside this view");}
        } else {
            let _=write!(out,"\nTown {:?} #{}\nResidents: {}  ·  Houses: {}\nReserves: food {}, wood {}, stone {}\nWorkshop: {}  ·  Hunger: {} ticks\n",
                town.culture,town.id,town.residents,town.houses,town.food,town.wood,town.stone,tier,town.hungry_ticks);
        }
        let gear = world.industry().equipment(town.id);
        if gear != aetherbox::industry::Equipment::default() {
            let _=writeln!(out,"Gathering multiplier: food {}%, wood {}%, stone {}% · Carry +{}",
                gear.food_permille / 10, gear.wood_permille / 10, gear.stone_permille / 10, gear.carry_bonus);
        }
        if let Some((check, preview)) = world.workshop_preview(town.id) {
            if let (Some(next), Some(cost)) = (preview.next, preview.cost) {
                let _=writeln!(out,"Next workshop: {} · Check at tick {check}", next.title(town.culture));
                let _=writeln!(out,"Cost: food {}, wood {}, stone {} · Food kept back: {}",
                    cost.food,cost.wood,cost.stone,preview.food_reserve);
                let missing = preview.shortfall;
                if missing.food > 0 || missing.wood > 0 || missing.stone > 0 {
                    let _=writeln!(out,"Still needed: food {}, wood {}, stone {}", missing.food, missing.wood, missing.stone);
                }
                let _=writeln!(out,"Now: {}", preview.blocker.map_or("Eligible at current supplies and site", workshop_status));
            } else if preview.blocker.is_none() {
                let _=writeln!(out,"Workshop progression complete");
            }
        }
        if let Some(target) = civ.towns().iter().filter(|t| t.id != town.id && t.residents > 0)
            .min_by_key(|t| (u32::from(t.x.abs_diff(town.x)) + u32::from(t.y.abs_diff(town.y)), t.id))
        {
            use aetherbox::civilizations::{VoyageError, VoyagePurpose::*};
            let _=writeln!(out,"Voyage check to nearest town #{}", target.id);
            let checks: &[(&str, aetherbox::civilizations::VoyagePurpose)] = if v020 {
                &[("Migration", Migration), ("Raid", Raid), ("Supply", Supply), ("Siege", Siege)]
            } else {
                &[("Migration", Migration), ("Raid", Raid), ("Supply", Supply)]
            };
            for &(name, purpose) in checks {
                let p = world.voyage_preview(town.id,target.id,purpose);
                if p.blocker == Some(VoyageError::Supplies) {
                    let _=writeln!(out,"{name}: need {} more wood and {} more food in reserve",
                        p.wood_cost.saturating_sub(town.wood),
                        p.food_required.unwrap_or(p.food_cost).saturating_sub(town.food));
                } else if let Some(reason) = p.blocker {
                    let _=writeln!(out,"{name}: {}", reason.label());
                } else if let (Some(crew),Some(edges)) = (p.passenger,p.route_edges) {
                    let _=writeln!(out,"{name}: ready · crew #{crew} · {edges} steps · Costs {} wood, {} food",
                        p.wood_cost,p.food_cost);
                }
            }
        }
    }
    let worker = worker.or_else(|| {
        if watched.is_some() { return None; }
        civ.workers().iter().filter(|w|w.x==x&&w.y==y&&w.hp>0).min_by_key(|w|w.id)
    });
    if let Some(worker) = worker {
        if let Some(kind)=world.lineage(worker.id) {
            if let Some(t)=civ.towns().iter().find(|t|t.id==worker.town) {
                let _=writeln!(out,"{}  ·  {} culture  ·  {}",kind.name(),t.culture.name(),
                    world.industry().tier(t.id).title(t.culture));
            }
        }
        if let Some(deeds)=aetherbox::renown::inspect(world,worker.id) {
            let _=writeln!(out,"{deeds}");
        }
        append_worker(&mut out, civ, worker, world.ruleset() == aetherbox::Ruleset::V020);
    }
    let _=write!(out,"\nTerrain · {:?}\nElevation: {} cm\nWater: {}  ·  Lava: {}  ·  Ice: {}\nTemperature (simulation tenths): {}\nSoil moisture: {}  ·  Vegetation: {}",
        cell.material,cell.elevation_cm,cell.water_mu,cell.lava_mu,cell.ice_mu,cell.temp_d10,
        cell.soil_moisture_mu,cell.vegetation_mu);
    if world.is_frontier() && out.len()>INSPECTION_CAPACITY {
        const NOTICE:&str="\nMore entries omitted from this view.";
        let limit=INSPECTION_CAPACITY-NOTICE.len();
        let end=out.as_bytes()[..limit].iter().rposition(|&b|b==b'\n')?;
        out.truncate(end);
        out.push_str(NOTICE);
    }
    (out.len()<=INSPECTION_CAPACITY).then_some(out)
}

/// Copies a read-only UTF-8 snapshot, bound to the most recent hit token.
///
/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
/// A non-null `out` must be aligned and writable for `cap` bytes in one
/// allocation, with exclusive access for the call. It may not alias Host storage.
/// Only the returned bytes form the UTF-8 result; there is no NUL terminator.
#[no_mangle]
pub unsafe extern "C" fn ab_android_inspector(p:*mut Host, token:u32, out:*mut u8, cap:usize) -> usize {
    boundary(0, || {
        let Some(host)=(unsafe {own(p)}) else{return 0};
        let Some([x,y])=host.inspected else{return 0};
        if out.is_null()||token!=inspected_token([x,y]){return 0}
        let watched = host.selected_creature.map(InspectionSubject::Bestiary).or(host.auxiliary_watch);
        let report = inspection_subject(&host.world, x, y, watched);
        let Some(report)=report else{return 0};
        if report.len()>cap{return 0}
        unsafe{ptr::copy_nonoverlapping(report.as_ptr(),out,report.len());}
        report.len()
    })
}

thread_local! {
    // All live/candidate Hosts share the game owner's worker. Reopening a
    // realm does not spawn another survey thread while a projection is active.
    static SURVEY: RefCell<Option<survey_worker::SurveyWorker>> = const { RefCell::new(None) };
}

/// Starts or polls a seed-only survey on the game owner. No projection work
/// runs here. Output is one status byte (0 unavailable, 1 pending, 2 ready,
/// 3 busy), followed only for ready by bounded UTF-8.
///
/// # Safety
/// A non-null `p` must be a live, exclusively accessed Host handle used on
/// its creating thread. A non-null `out` must be writable for `cap` bytes
/// in one allocation, disjoint from the Host and exclusively accessed.
#[no_mangle]
pub unsafe extern "C" fn ab_android_survey(
    p: *mut Host,
    token: u32,
    request_id: u64,
    world_revision: u64,
    surface_generation: u64,
    begin: bool,
    out: *mut u8,
    cap: usize,
) -> usize {
    boundary(0, || {
        use survey_worker::{SurveyPoll, SurveyRequest, SurveyStartError, SurveyWorker};
        let Some(host) = (unsafe { own(p) }) else { return 0; };
        let Some([x,y]) = host.inspected else { return 0; };
        if out.is_null() || cap == 0 || token != inspected_token([x,y])
            || request_id == 0 || surface_generation == 0
        {
            return 0;
        }
        let request = SurveyRequest {
            request_id,
            host_id: p as usize as u64,
            world_revision,
            surface_generation,
            seed: host.world.seed(),
            side: host.world.side(),
            tile: [x,y],
        };
        let (status, text) = SURVEY.with(|slot| {
            let mut slot = slot.borrow_mut();
            if begin && slot.is_none() {
                *slot = SurveyWorker::spawn().ok();
            }
            let Some(worker) = slot.as_mut() else { return (0, None); };
            if begin {
                let _ = worker.poll(None);
                return match worker.try_request(request) {
                    Ok(()) => (1, None),
                    Err(SurveyStartError::Busy) => (3, None),
                    Err(_) => (0, None),
                };
            }
            match worker.poll(Some(request)) {
                SurveyPoll::Pending => (1, None),
                SurveyPoll::Ready(sample) => (2, Some(format!(
                    "Seed geology projection · Tile {x}, {y}\nSide-view core {:?} · Region {} · {:?}\nUpper / middle / lower: {:?} / {:?} / {:?}\nThis seed projection is separate from the live, editable surface. It does not locate mineable ore.",
                    sample.core_xy, sample.region, sample.family, sample.strata[0], sample.strata[1], sample.strata[2],
                ))),
                _ => (0, None),
            }
        });
        let text = text.as_deref().unwrap_or("").as_bytes();
        if text.len() >= cap { return 0; }
        unsafe {
            out.write(status);
            ptr::copy_nonoverlapping(text.as_ptr(), out.add(1), text.len());
        }
        1 + text.len()
    })
}

/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
#[no_mangle]
pub unsafe extern "C" fn ab_android_inspection(p: *mut Host) -> u32 {
    boundary(0, || unsafe { own(p) }.and_then(|h| h.inspected).map_or(0,inspected_token))
}

/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
/// For an accepted non-null `bytes`, supply `len` initialized readable
/// bytes in one allocation, disjoint from Host storage and not mutated
/// during the call. No caller pointer is retained.
#[no_mangle]
pub unsafe extern "C" fn ab_android_import_eth1(p:*mut Host, token:u32, bytes:*const u8, len:usize) -> bool {
    boundary(false, || {
        let Some(host) = (unsafe { own(p) }) else { return false };
        let Some([x,y]) = host.inspected else { return false };
        if bytes.is_null()||len!=CARD_BYTES||token!=inspected_token([x,y]) { return false; }
        let Ok(card): Result<[u8;CARD_BYTES],_> = (unsafe {slice::from_raw_parts(bytes,len)}).try_into()
            else {return false};
        // Explicit schema/codec validation before the authoritative journal
        // operation; commit additionally checks habitat, bounds and lineage.
        if TraitCard::import_eth1(&card).is_err(){return false;}
        match host.journal.commit(&mut host.world, Command::Import{x,y,card}) {
            Ok(Receipt::Imported(id))=>{host.selected_creature=Some(id);host.auxiliary_watch=None;true},
            _=>false,
        }
    })
}

const GALLERY_PAGE_BYTES: usize = PAGE_SIDE * PAGE_SIDE * 4;
const GALLERY_QUADS: usize = 128;

/// # Safety
/// A non-null `out` must be aligned and writable for `cap` bytes in one
/// allocation, with exclusive access for the call. It may not overlap the immutable gallery image.
#[no_mangle]
pub unsafe extern "C" fn ab_android_gallery_atlas(out: *mut u8, cap: usize) -> usize {
    boundary(0, || {
        if out.is_null() || cap != GALLERY_PAGE_BYTES { return 0; }
        let Ok(page)=specimen_gallery::page() else { return 0 };
        if page.image.width!=PAGE_SIDE||page.image.height!=PAGE_SIDE||
            page.image.data.len()!=GALLERY_PAGE_BYTES { return 0; }
        unsafe{ptr::copy_nonoverlapping(page.image.data.as_ptr(),out,GALLERY_PAGE_BYTES);}
        GALLERY_PAGE_BYTES
    })
}

// Deliberately not passed a World or Host: this preview cannot step simulation or
// publish a species into the live game. Its page is immutable after the opt-in bake.
/// # Safety
/// When both pointers are non-null and the capacity is accepted, `floats`
/// must provide `16 * cap` initialized `f32` elements and `flags`
/// `cap` initialized `i32` elements. Each buffer must be aligned,
/// writable and in one allocation, disjoint from the other and exclusively
/// accessible for the call. Only the returned number of packet slots
/// contains results from this invocation.
#[no_mangle]
pub unsafe extern "C" fn ab_android_gallery_frame(w:u32,h:u32,phase:u32,floats:*mut f32,flags:*mut i32,cap:usize)->usize {
    boundary(0, || {
        let Some(pane)=pane(w,h) else{return 0};
        let Some(pose)=SpeciesPose::ALL.get(phase as usize).copied() else{return 0};
        if floats.is_null()||flags.is_null()||!(1..=MAX_QUADS).contains(&cap){return 0;}
        let Ok(page)=specimen_gallery::page() else{return 0};
        let packets=specimen_gallery::frame(page,pane,pose);
        if packets.is_empty()||packets.len()>cap||packets.len()>GALLERY_QUADS||
            packets.iter().any(|q|q.flags!=0&&q.flags!=u32::from(TEX_SELECTOR)){return 0;}
        let floats=unsafe{slice::from_raw_parts_mut(floats,cap*16)};
        let flags=unsafe{slice::from_raw_parts_mut(flags,cap)};
        for ((q,slots),flag) in packets.iter().zip(floats.chunks_exact_mut(16)).zip(flags) {
            slots.copy_from_slice(&[q.x0,q.y0,q.x1,q.y1,q.u0,q.v0,q.u1,q.v1,q.tr,q.tg,q.tb,q.ta,q.br,q.bg,q.bb,q.ba]);
            *flag=q.flags as i32;
        }
        packets.len()
    })
}

// Every caller must own the live, unique handle and use the Android game worker thread.
unsafe fn own<'a>(p: *mut Host) -> Option<&'a mut Host> {
    let host = unsafe { p.as_mut()? };
    (host.owner == thread::current().id()).then_some(host)
}

/// # Safety
/// A non-null `p` must be an owned, live handle returned by this module
/// and destroyed on its creating thread, without concurrent access or any
/// outstanding borrows. This consumes that handle: never call again with
/// the same pointer or use other copies of it. Null does nothing.
#[no_mangle]
pub unsafe extern "C" fn ab_android_destroy(p: *mut Host) {
    boundary((), || {
        if unsafe { own(p) }.is_some() {
            drop(unsafe { Box::from_raw(p) });
        }
    });
}

// Null out queries exact bytes. Non-null buffer points to cap writable bytes; metadata is separate.
/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
/// `w` and `h` must be distinct aligned writable `u32` locations when
/// both are non-null. A non-null `out` must be writable for `cap` bytes.
/// All writable regions must be disjoint from each other and the Host,
/// with exclusive access during the call. Null `out` queries size only;
/// the two dimension outputs may be written even if a copy is rejected.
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

/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
/// When both pointers are non-null and the capacity is accepted, `floats`
/// must provide `16 * cap` initialized `f32` elements and `flags`
/// `cap` initialized `i32` elements. Each buffer must be aligned,
/// writable and in one allocation, disjoint from the other and exclusively
/// accessible for the call. Only the returned number of packet slots
/// contains results from this invocation.
/// The buffers must also be disjoint from Host storage.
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
        let mut marked = None;
        if host.roaming.is_some(){host.tour_frame(pane,std::time::Instant::now());}
        if let Some(subject)=host.following {
            if let Some(tile)=host.follow_position(subject) {
                if let InspectionSubject::Worker(id) = subject { marked = Some((id, tile)); }
                let side=host.world.side();
                host.camera(pane).focus(side,pane,tile,None);
            } else {host.following=None;}
        }
        let camera = *host.camera(pane);
        host.chart.project(camera, pane);
        let mut packets = host.ui.frame_budgeted(&mut host.world, &host.atlas, camera, pane);
        if let Some((id, tile)) = marked {
            host.ui.append_follow_mark(id, tile, camera, pane, cap, &mut packets);
        }
        let selection = host.ui.paint_selection();
        if host.paint_gesture.as_ref().is_some_and(|pending| {
            !selection.is_some_and(|selected| pending.matches(selected, camera, pane))
        }) {
            // A frame on changed geometry must retire the gesture, not just
            // hide it until a later frame happens to use the old viewport.
            host.paint_gesture = None;
        }
        if host.passive_pan.as_ref().is_some_and(|pan| {
            selection.is_some() || pan.camera != camera || pan.pane != pane
        }) {
            host.passive_pan = None;
        }
        if let Some(spec) = host.paint_gesture.as_ref().and_then(paint_gesture::Gesture::preview_spec) {
            host.ui.append_skyfront_aim(spec, host.world.side(), camera, pane, cap, &mut packets);
        }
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
// Stop before the simulation or journal is touched when the replay envelope
// cannot truthfully record another tick. Non-budget failures stay distinct.
fn step_status(remaining: u64, advance: impl FnOnce() -> bool) -> i32 {
    if remaining == 0 { STEP_REPLAY_CEILING }
    else if advance() { 1 }
    else { STEP_REFUSED }
}

/// # Safety
/// A non-null `p` must be a live handle returned by this module, used on
/// its creating thread. The call must have exclusive access to the
/// handle and its contents for its duration; null is rejected.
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
        // Taps and brush releases each announce only their own outcome.
        if matches!(action, 3 | 8) {
            host.ui.clear_outcome();
        }
        if action == 9 {
            host.cancel_touch_drag();
            return 0;
        }
        let Some(pane) = pane(w, h) else {
            host.cancel_touch_drag();
            return if action==8 {paint_gesture::DISCARDED} else {0};
        };
        let side = host.world.side();
        if ![x, y, value].into_iter().all(f32::is_finite) {
            host.cancel_touch_drag();
            return if action==8 {paint_gesture::DISCARDED} else {0};
        }
        if host.ui.observing() && matches!(action,3|6..=8) {
            host.cancel_touch_drag();
            return 0;
        }
        if matches!(action,1|3|4|6) { host.following=None; }
        if matches!(action,1|3|4|6) || (action==2 && value>0.) {host.roaming=None;}
        if (6..=8).contains(&action) {
            let camera=*host.camera(pane);
            let point=[x,y];
            let pick=host.ui.paint_gesture_pick(&host.world,camera,pane,point);
            if action==6 {
                host.cancel_touch_drag();
                host.paint_gesture=pick.and_then(|(selection,tile)|paint_gesture::Gesture::start(selection,camera,pane,point,side,tile));
                if host.ui.paint_selection().is_none()
                    && camera.hit(side,pane,point).is_some()
                    && host.ui.paint_gesture_segment_clear(pane,point,point)
                {
                    host.passive_pan=Some(PassivePan { previous:point, camera,pane });
                }
                return 0;
            }
            if let Some(mut pan)=host.passive_pan.take() {
                if pan.camera==camera && pan.pane==pane
                    && host.ui.paint_selection().is_none()
                    && host.ui.paint_gesture_segment_clear(pane,pan.previous,point)
                {
                    {
                        let cam=host.camera(pane);
                        cam.pan(side,pane,[point[0]-pan.previous[0],point[1]-pan.previous[1]]);
                        pan.camera=*cam;
                    }
                    pan.previous=point;
                    if action==7 {host.passive_pan=Some(pan);}
                }
                // Existing code 1 is a UI-only completion, not a receipt.
                return if action==8 {1} else {0};
            }
            let Some(mut pending)=host.paint_gesture.take() else {return if action==8 {paint_gesture::DISCARDED} else {0};};
            if let Some((selection,tile))=pick {
                if pending.matches(selection,camera,pane)
                    && host.ui.paint_gesture_segment_clear(pane,pending.previous(),point)
                    && pending.sample(point,tile) {
                    if action==8 {
                        let (journal,world,ui)=(&mut host.journal,&mut host.world,&mut host.ui);
                        return pending.finish(|command| journal.commit(world,command),ui);
                    }
                    host.paint_gesture=Some(pending);
                    return 0;
                }
            }
            return if action==8 {paint_gesture::DISCARDED} else {0};
        }
        // Presentation-only, with the same owner/surface route as camera inputs.
        if action == 17 {
            if !matches!(value, 0.0 | 1.0) { return 0; }
            return i32::from(host.pantheon.set_listening(&host.world,value==1.0));
        }
        if action == 10 {
            use aetherbox::political::PoliticalLayer;
            let layer = match value {
                0.0 => PoliticalLayer::Off,
                1.0 => PoliticalLayer::Claims,
                2.0 => PoliticalLayer::Diplomacy,
                3.0 => PoliticalLayer::Combined,
                _ => return 0,
            };
            host.cancel_touch_drag();
            host.ui.set_layer(layer);
            return 1;
        }
        if matches!(action, 0 | 1 | 2 | 4 | 5) { host.ui.cancel_wardglint(); }
        // Ticks and read-only cartography can interleave with an ongoing stroke.
        // Inputs that change its camera or tool still discard the candidate.
        if !matches!(action, 0 | 20) { host.cancel_touch_drag(); }
        match action {
            0 => step_status(host.journal.replay_ticks_remaining(), || {
                if host.journal.advance(&mut host.world).is_err(){return false;}
                host.pantheon.observe(&mut host.world,&mut host.journal);
                true
            }),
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
                    Ok(Tap::ReplayCapped) => STEP_REPLAY_CEILING,
                    Ok(Tap::Paused(true)) => 2,
                    Ok(Tap::Paused(false)) => 3,
                    Ok(Tap::Outside) | Err(_) => 0,
                    Ok(Tap::Action(_)|Tap::Stepped) => 4,
                    Ok(Tap::Inspected(x,y)) => {set_inspection(host,x,y);5},
                    Ok(_) => 1,
                }
            }
            4 => {
                host.camera = Some(Camera::explore(side, pane));
                1
            }
            5 => {
                host.ui.set_paused(value == 0.0);
                1
            }
            11 if value==0. || value==1. => {
                host.roaming=None;
                host.ui.observe(value==1.);
                1
            }
            20 if value.fract() == 0. && (0.0..=16_777_215.).contains(&value) => {
                let id = value as u32;
                if id != 0 && host.world.civilizations().population(id)==0 {return 0;}
                host.chart.seat=id;
                1
            }
            19 if value.fract() == 0. && (0.0..6.).contains(&value) =>
                i32::from(host.visit(pane, value as usize)),
            18 if value.fract()==0. && (1.0..=5.0).contains(&value) => i32::from(host.start_roaming(pane,value as u8)),
            12 if value.fract()==0. && value.abs()<=16_777_215. => {
                if !host.navigate(pane,value as i32){return 0;}
                host.roaming=None;
                1
            }
            13 if (0.0..=2.8).contains(&value) => {
                host.ui.tool_scale((value>0.).then_some(value));
                1
            }
            // Observation-only double tap. Never route a camera gesture into a
            // selected power, and leave tracking intact on empty margins.
            14 if host.ui.observing() => {
                let Some(tile) = host.camera(pane).hit(side, pane, [x, y]) else {
                    return 0;
                };
                host.following = None;
                host.roaming=None;
                host.camera(pane).focus(side, pane, tile, Some(7.0));
                1
            }
            _ => 0,
        }
    })
}

#[cfg(test)]
#[path = "../../../tests/support/civic_fixture.rs"]
mod civic_expansion_abi_fixture;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_v020_new_world_all_six_presets_save_reopen() {
        let cases = [
            (0, 4507, 64, false),
            (1, 7, 64, false),
            (2, 42, 64, false),
            (3, 4507, 96, true),
            (4, 3, 128, false),
            (5, 17, 64, false),
        ];
        fn save(owner: *mut Host) -> Vec<u8> {
            unsafe {
                let n = ab_android_save(owner, ptr::null_mut(), 0);
                assert!(n >= 32);
                let mut bytes = vec![0; n];
                assert_eq!(ab_android_save(owner, bytes.as_mut_ptr(), n), n);
                bytes
            }
        }
        for (preset, seed, side, ecology) in cases {
            let owner = ab_android_create_sized(seed, preset | RULESET_V020_FLAG, ecology, side);
            assert!(!owner.is_null(), "preset={preset} seed={seed} side={side} ecology={ecology}");
            let bytes = save(owner);
            unsafe { ab_android_destroy(owner) };
            assert_eq!(&bytes[..4], b"ABJ8");
            let reopened = unsafe { ab_android_reopen(bytes.as_ptr(), bytes.len()) };
            assert!(!reopened.is_null(), "native reopen failed for preset={preset}");
            let world = &unsafe { own(reopened) }.expect("native owner").world;
            assert_eq!(
                (world.seed(), world.side(), world.ruleset()),
                (seed, side as u16, aetherbox::Ruleset::V020),
            );
            assert_eq!(bytes[14], preset as u8, "ABJ8 preset selector");
            assert_eq!(save(reopened), bytes);
            unsafe { ab_android_destroy(reopened) };
        }
        println!("\nAETHERB0X_NEW_WORLD_HOST_PASS presets=6 save_reopen=exact");
    }

    #[test]
    fn observation_focus_pan_and_fit_are_read_only_even_at_corners() {
        let p = ab_android_create_sized(4507, 3 | RULESET_V020_FLAG, false, 64);
        assert!(!p.is_null());
        let pane = [320, 440];
        let action = |op, x, y, value| unsafe {
            ab_android_action(p, pane[0].into(), pane[1].into(), op, x, y, value)
        };
        let camera = || unsafe { *own(p).unwrap().camera(pane) };
        let original = camera();
        let before = unsafe { own(p).unwrap().journal.encode() };
        assert_eq!(action(14, 2., 62., 1.), 0);
        assert_eq!(action(11, 0., 0., 1.), 1);
        assert_eq!(action(14, 2., 2., 1.), 0);
        assert_eq!(camera(), original);
        assert_eq!(action(14, 2., 62., 1.), 1);
        assert_eq!(camera().hit(64, pane, [160., 220.]), Some([0, 0]));
        assert_eq!(action(1, -4000., -4000., 1.), 1);
        assert_eq!(camera().hit(64, pane, [160., 220.]), Some([63, 63]));
        assert_eq!(action(4, 0., 0., 1.), 1);
        assert_eq!(camera(), original);
        assert_eq!(action(1, 50., 30., 1.), 1);
        assert_eq!(camera().hit(64, pane, [210., 250.]), Some([32, 32]));
        assert_eq!(action(11, 0., 0., 0.), 1);
        assert_eq!(unsafe { own(p).unwrap().journal.encode() }, before);
        unsafe { ab_android_destroy(p) };
    }

    #[test]
    fn brush_mode_drags_pan_only_for_non_brush_actions_without_writing_gameplay() {
        let p = ab_android_create_sized(4507, 3 | RULESET_V020_FLAG, false, 64);
        assert!(!p.is_null());
        let pane = [320, 440];
        let action = |op, x, y, value| unsafe {
            ab_android_action(p, pane[0].into(), pane[1].into(), op, x, y, value)
        };
        let save = || unsafe {
            let n = ab_android_save(p, ptr::null_mut(), 0);
            let mut out = vec![0; n];
            assert_eq!(ab_android_save(p, out.as_mut_ptr(), n), n);
            out
        };
        let camera = || unsafe { *own(p).unwrap().camera(pane) };
        let old_journal = save();
        let old_world = unsafe { own(p).unwrap().world.canonical_bytes().unwrap() };
        assert!(unsafe { own(p).unwrap().ui.paint_selection().is_none() });
        assert_eq!(action(2, 160., 220., 2.0), 1);
        let before = camera();

        assert_eq!(action(6, 110., 140., 1.), 0);
        assert_eq!(camera(), before, "start does not move the camera");
        // A forced map survey must not break the native touch sequence.
        assert_eq!(action(20, 0., 0., 0.), 1);
        assert_eq!(action(7, 136., 155., 1.), 0);
        assert_ne!(camera(), before);
        assert_eq!(action(8, 150., 160., 1.), 1);
        let mut expected = before;
        expected.pan(64, pane, [26., 15.]);
        expected.pan(64, pane, [14., 5.]);
        assert_eq!(camera(), expected);
        assert_eq!(save(), old_journal);
        assert_eq!(unsafe { ab_android_inspection(p) }, 0);

        // A drag begun in the drawer cannot pick up the map on release.
        assert_eq!(action(6, 150., 428., 1.), 0);
        assert_eq!(action(8, 120., 160., 1.), paint_gesture::DISCARDED);
        assert_eq!(camera(), expected);
        // A HUD crossing cancels that segment and any later movement.
        assert_eq!(action(6, 110., 140., 1.), 0);
        assert_eq!(action(7, 150., 428., 1.), 0);
        assert_eq!(action(8, 120., 160., 1.), paint_gesture::DISCARDED);
        assert_eq!(camera(), expected);

        assert_eq!(action(6, 110., 140., 1.), 0);
        assert_eq!(action(9, 0., 0., 1.), 0); // Java's pinch/cancel route.
        assert_eq!(action(8, 140., 160., 1.), paint_gesture::DISCARDED);
        assert_eq!(camera(), expected);
        // A short touch still cancels the drag candidate and inspects a real tile.
        assert_eq!(action(6, 110., 140., 1.), 0);
        assert_eq!(action(9, 0., 0., 1.), 0);
        assert_eq!(action(3, 110., 140., 1.), 5);
        assert_ne!(unsafe { ab_android_inspection(p) }, 0);

        // A changed pane must invalidate the prior drag rather than replay it.
        assert_eq!(action(6, 110., 140., 1.), 0);
        let _ = unsafe { ab_android_action(p, 320, 442, 8, 140., 160., 1.) };
        let after_fold = camera();
        assert_eq!(action(8, 140., 160., 1.), paint_gesture::DISCARDED);
        assert_eq!(camera(), after_fold);
        assert_eq!(save(), old_journal);
        assert_eq!(unsafe { own(p).unwrap().world.canonical_bytes().unwrap() }, old_world);
        unsafe { ab_android_destroy(p); }
    }

    #[test]
    fn native_weather_drag_authors_one_directional_front_and_replays_the_effect() {
        use aetherbox::{
            hud::{Action, Category, Hud, HudHit},
            powers::Direction,
            skyfronts::FrontKind,
            Tool,
        };
        const PANE: [u16; 2] = [320, 440];

        fn action(p: *mut Host, op: u32, [x, y]: [f32; 2]) -> i32 {
            unsafe { ab_android_action(p, PANE[0].into(), PANE[1].into(), op, x, y, 1.) }
        }
        fn pick(hud: Hud, finds: impl Fn(Hud) -> bool) -> Option<[f32; 2]> {
            for y in (220..440).step_by(2) {
                for x in (4..320).step_by(4) {
                    let mut probe = hud;
                    let point = [x as f32, y as f32];
                    if probe.tap(PANE, point[0], point[1]) == HudHit::Consumed && finds(probe) {
                        return Some(point);
                    }
                }
            }
            None
        }
        fn button(p: *mut Host, h: &mut Hud, point: [f32; 2]) {
            assert_eq!(h.tap(PANE, point[0], point[1]), HudHit::Consumed);
            assert_eq!(action(p, 3, point), 1);
        }
        fn front(p: *mut Host, h: &mut Hud, kind: FrontKind) {
            for _ in 0..8 {
                if let Some(point) = pick(*h, |h| h.selected() == Action::Skyfront(kind)) {
                    button(p, h, point);
                    return;
                }
                button(p, h, [268., 364.]); // Real Next on this compact pane.
            }
            panic!("weather front {kind:?} not found");
        }
        fn save(p: *mut Host) -> Vec<u8> {
            unsafe {
                let n = ab_android_save(p, ptr::null_mut(), 0);
                let mut out = vec![0; n];
                assert!(n >= 32);
                assert_eq!(ab_android_save(p, out.as_mut_ptr(), n), n);
                out
            }
        }
        fn aim_packet(p: *mut Host, h: u32, color: [f32; 3]) -> Vec<[f32; 4]> {
            let mut floats = vec![0.; MAX_QUADS * 16];
            let mut flags = vec![0; MAX_QUADS];
            let len = unsafe {
                ab_android_frame(p, PANE[0].into(), h, floats.as_mut_ptr(), flags.as_mut_ptr(), MAX_QUADS)
            };
            assert!(len > 0 && len <= MAX_QUADS);
            floats.chunks_exact(16).zip(flags).take(len).filter_map(|(q, flag)| {
                (flag == 0 && q[8..11] == color && [0.53, 0.89, 0.96].contains(&q[11]))
                    .then_some([q[0], q[1], q[2], q[3]])
            }).collect()
        }

        fn report(p: *mut Host) -> String {
            unsafe {
                let n = ab_android_prepare_export(p, LAST_OUTCOME_TEXT);
                let mut out = vec![0; n];
                assert!(n > 0);
                assert_eq!(ab_android_take_export(p, out.as_mut_ptr(), n), n);
                String::from_utf8(out).unwrap()
            }
        }

        let p = ab_android_create_sized(4507, 3 | RULESET_V020_FLAG, false, 64);
        assert!(!p.is_null());
        let mut h = Hud::default();
        h.set_dock_expanded(false);
        let weather = pick(h, |h| h.category() == Category::Weather).unwrap();
        button(p, &mut h, weather);
        front(p, &mut h, FrontKind::Rain);

        let screen = |x: u16, y: u16| [5. * (f32::from(x) + 0.5), 60. + 5. * (f32::from(y) + 0.5)];
        let eligible = |w: &World, x, y| w.cell(x, y).is_some_and(|c| {
            c.material.is_solid() && !c.burning && c.lava_mu == 0 && c.ice_mu == 0
                && c.water_mu < 30_000 && c.temp_d10 > -600
        });
        let (x, y) = unsafe {
            let w = &own(p).unwrap().world;
            (16..28).flat_map(|y| (6..24).map(move |x| (x, y)))
                .find(|&(x, y)| eligible(w, x, y) && eligible(w, x+18, y+2))
                .expect("real solid weather anchors")
        };
        let anchor = screen(x, y);
        let tip = screen(x + 4, y + 1);
        let original = save(p);
        let rain_ink = [0.18, 0.78, 0.99];
        let snow_ink = [0.91, 0.83, 1.0];
        assert!(aim_packet(p, PANE[1].into(), rain_ink).is_empty());
        assert_eq!(action(p, 6, anchor), 0);
        assert_eq!(action(p, 7, tip), 0);
        let preview = aim_packet(p, PANE[1].into(), rain_ink);
        assert_eq!(preview.len(), 7); // Five strips, origin, and arrow endpoint.
        for [x0, y0, x1, y1] in preview {
            assert!(0.0 <= x0 && x0 < x1 && x1 <= 320.0);
            assert!(60.0 <= y0 && y0 < y1 && y1 < 360.0);
        }
        assert!(aim_packet(p, PANE[1].into(), snow_ink).is_empty());
        assert_eq!(save(p), original);
        assert_eq!(action(p, 8, anchor), paint_gesture::DISCARDED);
        assert_eq!(report(p), "REJECTED: Drag to another tile to set the front's path");
        assert_eq!(save(p), original); // Ending where the drag began is not a cast.
        assert!(aim_packet(p, PANE[1].into(), rain_ink).is_empty());

        assert_eq!(action(p, 6, anchor), 0);
        assert_eq!(action(p, 7, tip), 0);
        assert!(!aim_packet(p, PANE[1].into(), rain_ink).is_empty());
        assert_eq!(action(p, 9, anchor), 0);
        assert!(aim_packet(p, PANE[1].into(), rain_ink).is_empty());
        assert_eq!(action(p, 8, tip), paint_gesture::DISCARDED);
        assert_eq!(action(p, 6, anchor), 0);
        assert_eq!(action(p, 8, [160., 427.]), paint_gesture::DISCARDED);
        assert_eq!(action(p, 6, anchor), 0);
        assert_eq!(action(p, 7, tip), 0);
        assert!(aim_packet(p, 442, rain_ink).is_empty());
        assert!(aim_packet(p, PANE[1].into(), rain_ink).is_empty());
        assert_eq!(action(p, 8, tip), paint_gesture::DISCARDED);
        assert_eq!(save(p), original);

        // Invalidating a gesture never writes, but a valid release creates one
        // native eastbound front, not one front per intermediate sample.
        assert_eq!(action(p, 6, anchor), 0);
        assert_eq!(action(p, 7, screen(x + 2, y + 1)), 0);
        assert_eq!(action(p, 8, tip), paint_gesture::COMMITTED);
        assert_eq!(report(p), "OK: Rain front: east · 5 strips");
        assert_eq!(save(p).len(), original.len() + 32);
        unsafe {
            let fronts = own(p).unwrap().world.skyfronts().unwrap().fronts();
            assert_eq!(fronts.len(), 1);
            assert_eq!(fronts[0].center, (x, y));
            assert_eq!(fronts[0].direction, Direction::East);
            assert_eq!(fronts[0].half_width, 1);
            assert_eq!(fronts[0].remaining, 5);
        }
        // Duplicate cast is refused by the authoritative weather owner.
        let one = save(p);
        assert_eq!(action(p, 6, anchor), 0);
        assert_eq!(action(p, 8, tip), paint_gesture::DISCARDED);
        assert!(report(p).starts_with("REJECTED: Rain front rejected: "));
        assert_eq!(save(p), one);
        assert_eq!(action(p, 0, anchor), 1);
        unsafe {
            let fronts = own(p).unwrap().world.skyfronts().unwrap();
            assert_eq!(fronts.fronts()[0].center, (x + 1, y));
            assert!(fronts.totals().rain_mu > 0);
        }

        // The new snow path clamps length to the existing HUD's default
        // six-strip limit instead of promising the distant pointer endpoint.
        let sx = x + 18;
        let sy = y + 2;
        unsafe {
            let owner = own(p).unwrap();
            owner.journal.commit(&mut owner.world, Command::Terrain {
                x: sx, y: sy, tool: Tool::Rain,
            }).unwrap();
        }
        front(p, &mut h, FrontKind::Snow);
        assert_eq!(action(p, 6, screen(sx, sy)), 0);
        assert_eq!(action(p, 7, screen(sx + 2, sy - 8)), 0);
        assert_eq!(aim_packet(p, PANE[1].into(), snow_ink).len(), 8);
        assert!(aim_packet(p, PANE[1].into(), rain_ink).is_empty());
        assert_eq!(action(p, 8, screen(sx + 2, sy - 8)), paint_gesture::COMMITTED);
        assert_eq!(report(p), "OK: Snow front: north · 6 strips");
        assert_eq!(action(p, 0, anchor), 1);
        unsafe { assert!(own(p).unwrap().world.skyfronts().unwrap().totals().chilled_d10 > 0); }

        // A single normal tap still uses the HUD's unchanged preset direction
        // and full requested lifetime; it remains one normal command.
        let tapped = save(p);
        let ordinary = h.skyfront_spec(sx + 10, sy, FrontKind::Snow);
        assert_eq!(ordinary.direction, Direction::East);
        assert_eq!(action(p, 3, screen(sx + 10, sy)), 4);
        assert_eq!(save(p).len(), tapped.len() + 32);
        unsafe {
            let fronts = own(p).unwrap().world.skyfronts().unwrap().fronts();
            let latest = fronts.last().unwrap();
            assert_eq!(latest.direction, ordinary.direction);
            assert_eq!(latest.remaining, ordinary.steps);
            assert_eq!(latest.center, (sx + 10, sy));
        }

        let bytes = save(p);
        let (mut cold_j, mut cold_w) = Journal::reopen(&bytes).unwrap();
        assert_eq!(cold_j.encode(), bytes);
        for step in 0..=7 {
            unsafe { assert_eq!(cold_w.canonical_bytes().unwrap(), own(p).unwrap().world.canonical_bytes().unwrap()); }
            if step != 7 {
                cold_j.advance(&mut cold_w).unwrap();
                assert_eq!(action(p, 0, anchor), 1);
            }
        }
        assert!(cold_w.skyfronts().unwrap().fronts().is_empty());
        unsafe { ab_android_destroy(p); }
    }

    #[test]
    fn waterline_native_touch_uses_force_point_cells_and_exact_replay() {
        use aetherbox::{
            hud::{Action, Category, Hud, HudHit},
            powers::{Intensity, Power},
            Ruleset, Tool,
        };
        use eidolith::entropy::EntropyMaterial;
        const PANE: [u16; 2] = [320, 440];

        // The mirror uses the public hit test only to locate actual drawer
        // buttons. The owning UI receives every select/move through its ABI.
        fn pick(hud: Hud, finds: impl Fn(Hud) -> bool) -> Option<[f32; 2]> {
            for y in (220..440).step_by(2) {
                for x in (4..320).step_by(4) {
                    let mut probe = hud;
                    let point = [x as f32, y as f32];
                    if probe.tap(PANE, point[0], point[1]) == HudHit::Consumed && finds(probe) {
                        return Some(point);
                    }
                }
            }
            None
        }

        fn action(p: *mut Host, op: u32, [x, y]: [f32; 2]) -> i32 {
            unsafe { ab_android_action(p, PANE[0].into(), PANE[1].into(), op, x, y, 1.) }
        }

        fn use_button(p: *mut Host, hud: &mut Hud, point: [f32; 2]) {
            assert_eq!(hud.tap(PANE, point[0], point[1]), HudHit::Consumed);
            assert_eq!(action(p, 3, point), 1);
        }

        fn power(p: *mut Host, hud: &mut Hud, target: Power) {
            for _ in 0..8 {
                if hud.selected() == Action::Power(target) {
                    return;
                }
                if let Some(point) = pick(*hud, |h| h.selected() == Action::Power(target)) {
                    use_button(p, hud, point);
                    return;
                }
                use_button(p, hud, [268., 364.]); // Actual Next button on the compact HUD.
            }
            panic!("weather power {target:?} not found");
        }

        fn force(p: *mut Host, hud: &mut Hud, target: Intensity) {
            for _ in 0..8 {
                if let Some(point) = pick(*hud, |h| {
                    h.brush().is_some_and(|b| b.intensity == target)
                        && hud.brush() != h.brush()
                        && hud.selected() == h.selected()
                }) {
                    use_button(p, hud, point);
                    return;
                }
                use_button(p, hud, [268., 364.]); // Compact Weather paginates Force.
            }
            panic!("native Force {target:?} not found");
        }

        fn save(p: *mut Host) -> Vec<u8> {
            unsafe {
                let n = ab_android_save(p, ptr::null_mut(), 0);
                assert!(n >= 32);
                let mut out = vec![0u8; n];
                assert_eq!(ab_android_save(p, out.as_mut_ptr(), n), n);
                out
            }
        }

        fn report(p: *mut Host) -> String {
            unsafe {
                let n = ab_android_prepare_export(p, LAST_OUTCOME_TEXT);
                let mut out = vec![0u8; n];
                if n > 0 {
                    assert_eq!(ab_android_take_export(p, out.as_mut_ptr(), n), n);
                }
                String::from_utf8(out).unwrap()
            }
        }

        for ruleset in [Ruleset::V010, Ruleset::V020] {
            let p = ab_android_create_sized(
                4507,
                3 | if ruleset == Ruleset::V020 { RULESET_V020_FLAG } else { 0 },
                false,
                64,
            );
            assert!(!p.is_null());
            let mut hud = Hud::default();
            hud.set_dock_expanded(false);
            let weather = pick(hud, |h| h.category() == Category::Weather).unwrap();
            use_button(p, &mut hud, weather);
            power(p, &mut hud, Power::RainHalo);
            force(p, &mut hud, Intensity::Gentle);
            force(p, &mut hud, Intensity::Steady);
            force(p, &mut hud, Intensity::Grand);
            let (col, row) = unsafe {
                let w = &own(p).unwrap().world;
                (15..25).flat_map(|y| (4..28).map(move |x| (x, y)))
                    .find(|&(x, y)| (x..=x+3).all(|i| w.cell(i, y).is_some_and(|c|
                        c.material != EntropyMaterial::Bedrock && c.water_mu == 0)))
                    .expect("four dry cells")
            };
            let xy = |x: u16, y: u16| [5. * (f32::from(x) + 0.5), 60. + 5. * (f32::from(y) + 0.5)];
            let origin = xy(col, row);
            let end = xy(col + 2, row);
            let original = save(p);
            assert_eq!(action(p, 6, origin), 0);
            assert_eq!(action(p, 7, end), 0);
            assert_eq!(save(p), original);
            assert_eq!(action(p, 8, origin), paint_gesture::COMMITTED);
            assert_eq!(report(p), "OK: Rain line: 3 of 3 tiles changed · 3 recorded");
            assert_eq!(save(p).len() - original.len(), 3 * 32);
            unsafe {
                let w = &own(p).unwrap().world;
                for x in col..=col+2 { assert_eq!(w.cell(x, row).unwrap().water_mu, 720); }
                assert_eq!(w.cell(col+3, row).unwrap().water_mu, 0);
            }

            // Select Dryspell and keep exercising the same actual route;
            // the native force retained across weather actions is still Grand.
            power(p, &mut hud, Power::Dryspell);
            let dry_before = save(p);
            assert_eq!(action(p, 6, origin), 0);
            assert_eq!(action(p, 8, end), paint_gesture::COMMITTED);
            assert_eq!(report(p), "OK: Dry line: 3 of 3 tiles changed · 3 recorded");
            assert_eq!(save(p).len() - dry_before.len(), 3 * 32);
            unsafe {
                let w = &own(p).unwrap().world;
                for x in col..=col+2 { assert_eq!(w.cell(x, row).unwrap().water_mu, 150); }
                assert_eq!(w.cell(col+3, row).unwrap().water_mu, 0);
            }

            let cancel_before = save(p);
            assert_eq!(action(p, 6, origin), 0);
            assert_eq!(action(p, 9, origin), 0); // Android cancel/pinch.
            assert_eq!(action(p, 8, end), paint_gesture::DISCARDED);
            assert_eq!(report(p), ""); // No stale accepted Waterline message.
            assert_eq!(action(p, 6, origin), 0);
            assert_eq!(
                unsafe { ab_android_action(p, PANE[0].into(), 442, 8, end[0], end[1], 1.) },
                paint_gesture::DISCARDED
            );
            assert_eq!(action(p, 6, origin), 0);
            assert_eq!(action(p, 8, [160., 427.]), paint_gesture::DISCARDED); // Drawer backing.
            assert_eq!(action(p, 6, origin), 0);
            assert_eq!(action(p, 8, xy(col + 24, row)), paint_gesture::DISCARDED); // Budget.
            assert_eq!(save(p), cancel_before);

            // Fill only the target using pre-existing public terrain commands:
            // a stationary native stroke then records exactly one zero-write
            // row, not an invented water change and not a rejected action.
            power(p, &mut hud, Power::RainHalo);
            unsafe {
                let host = own(p).unwrap();
                for _ in 0..67 {
                    host.journal.commit(&mut host.world, Command::Terrain {
                        x: col, y: row, tool: Tool::Rain,
                    }).unwrap();
                }
                assert_eq!(host.world.cell(col, row).unwrap().water_mu, 32_000);
            }
            let saturated = save(p);
            let unchanged = unsafe { own(p).unwrap().world.canonical_bytes().unwrap() };
            assert_eq!(action(p, 6, origin), 0);
            assert_eq!(action(p, 8, origin), paint_gesture::COMMITTED);
            assert_eq!(report(p), "OK: Rain line: 0 of 1 tiles changed · 1 recorded");
            let bytes = save(p);
            assert_eq!(bytes.len() - saturated.len(), 32);
            assert_eq!(&bytes[..4], if ruleset == Ruleset::V020 { b"ABJ8" } else { b"ABJ1" });
            let (cold_j, cold_w) = Journal::reopen(&bytes).unwrap();
            assert_eq!(cold_j.encode(), bytes);
            assert_eq!(cold_w.canonical_bytes().unwrap(), unchanged);
            unsafe {
                assert_eq!(own(p).unwrap().world.canonical_bytes().unwrap(), unchanged);
                ab_android_destroy(p);
            }
        }
    }

    mod civic_expansion_abi {
        use super::*;
        use aetherbox::{
            civilizations::{Culture, EventKind, MIGRATION_FOOD, MIGRATION_WOOD},
            hud::{Category, Hud, HudCommand, HudHit},
        };
        use crate::civic_expansion_abi_fixture as fixture;

        const PANE: [u16; 2] = [320, 440];

        struct AbiWorld(*mut Host);
        impl AbiWorld {
            fn reopen(bytes: &[u8]) -> Self {
                let p = unsafe { ab_android_reopen(bytes.as_ptr(), bytes.len()) };
                assert!(!p.is_null());
                Self(p)
            }
            fn save(&self) -> Vec<u8> {
                unsafe {
                    let n = ab_android_save(self.0, ptr::null_mut(), 0);
                    assert!(n >= 32);
                    let mut bytes = vec![0; n];
                    assert_eq!(ab_android_save(self.0, bytes.as_mut_ptr(), n), n);
                    bytes
                }
            }
            fn action(&self, op: u32, x: f32, y: f32) -> i32 {
                unsafe { ab_android_action(self.0, PANE[0].into(), PANE[1].into(), op, x, y, 1.) }
            }
            fn owner(&mut self) -> &mut Host {
                unsafe { own(self.0).unwrap() }
            }
        }
        impl Drop for AbiWorld {
            fn drop(&mut self) {
                unsafe { ab_android_destroy(self.0) };
            }
        }

        #[test]
        fn goblin_tools_export_the_named_town_or_dispatch_once() {
            for (pages, column, expected, towns) in [
                (4, 230., "OK: Rivetkin goblins founded Brasshollow", 5),
                (5, 80., "OK: Rivetkin goblins set out northeast of Sunford", 4),
            ] {
                let raw = ab_android_create_sized(9181, 0x2709, false, 64);
                assert!(!raw.is_null());
                let mut game = AbiWorld(raw);
                assert_eq!(game.owner().world.civilizations().towns().len(), 4);
                // In this compact pane Found goblins ends the fifth page.
                // Send goblins is the only item on the next page.
                assert_eq!(game.action(3, 50., 420.), 1);
                for _ in 0..pages {
                    assert_eq!(game.action(3, 268., 364.), 1);
                }
                assert_eq!(game.action(3, column, 340.), 1);
                assert_eq!(game.action(3, 50., 420.), 1);
                let camera = *game.owner().camera(PANE);
                let [x, y] = camera.origin(PANE);
                assert_eq!(game.action(3, x + 31.5 * camera.pitch(), y + 33.5 * camera.pitch()), 4);
                let saved = game.save();
                assert_eq!(game.owner().world.civilizations().towns().len(), towns);
                unsafe {
                    let n = ab_android_prepare_export(raw, LAST_OUTCOME_TEXT);
                    assert!((1..=512).contains(&n));
                    let mut text = vec![0; n];
                    assert_eq!(ab_android_take_export(raw, text.as_mut_ptr(), n), n);
                    assert_eq!(std::str::from_utf8(&text).unwrap(), expected);
                    // Opening the drawer must not repeat a successful order.
                    assert_eq!(game.action(3, 50., 420.), 1);
                    assert_eq!(ab_android_prepare_export(raw, LAST_OUTCOME_TEXT), 0);
                }
                assert_eq!(game.save(), saved);
            }
        }

        fn enable_live_council(host: &AbiWorld) {
            // Use only the public HUD hit test to find the real compact button;
            // every actual category/page/toggle pick still goes through the host ABI.
            let mut probe = Hud::default();
            let towns = [50., 420.];
            assert_eq!(probe.tap(PANE, towns[0], towns[1]), HudHit::Consumed);
            assert_eq!(probe.category(), Category::Towns);
            assert_eq!(host.action(3, towns[0], towns[1]), 1);
            for _ in 0..24 {
                let page_probe = probe;
                for y in (252..358u16).step_by(4) {
                    for x in (8..312u16).step_by(8) {
                        if probe.tap(PANE, x.into(), y.into())
                            == HudHit::Command(HudCommand::ToggleCivicExpansion)
                        {
                            assert_eq!(host.action(3, x.into(), y.into()), 4);
                            return;
                        }
                        // Trial probes must not change the actual pagination.
                        // Copying HUD below also protects hover/selection state.
                        probe = page_probe;
                    }
                }
                let pager = [268., 364.];
                assert_eq!(probe.tap(PANE, pager[0], pager[1]), HudHit::Consumed);
                assert_eq!(host.action(3, pager[0], pager[1]), 1);
            }
            panic!("compact Towns menu did not expose Civic expansion");
        }

        fn renew(host: &mut AbiWorld, pattern: u16) {
            let host = host.owner();
            fixture::renew(&mut host.journal, &mut host.world, pattern);
        }

        #[test]
        fn android_civic_expansion_is_opt_in_paid_and_exact_through_portable_reopen() {
            for (seed, founding_tick, pattern) in fixture::CASES {
                let (source, _) = fixture::late_founder(seed, founding_tick, pattern);
                let baseline = source.encode();
                assert_eq!(&baseline[..4], b"ABJ1");
                let mut live = AbiWorld::reopen(&baseline);
                let mut off = AbiWorld::reopen(&baseline);
                assert!(!live.owner().world.civic_expansion());
                assert!(!off.owner().world.civic_expansion());
                enable_live_council(&live);
                assert!(live.owner().world.civic_expansion());
                fixture::assert_no_manual_launch(&live.save());

                let lease = loop {
                    let tick = live.owner().world.tick();
                    if tick >= 32 {
                        break None;
                    }
                    if tick % (2 + u64::from(pattern)) == 0 {
                        renew(&mut live, pattern);
                        renew(&mut off, pattern);
                    }
                    assert_eq!(live.action(0, 0., 0.), 1);
                    assert_eq!(off.action(0, 0., 0.), 1);
                    let on = &live.owner().world;
                    let control = &off.owner().world;
                    assert_eq!(control.civilizations().towns().len(), 1);
                    assert!(control.migration_status().is_none());
                    if let Some(status) = on.migration_status() {
                        assert_eq!(on.tick(), 32);
                        assert!(on.civilizations().events().any(|event| {
                            event.tick == 32 && event.town == 1 && event.kind == EventKind::Birth
                        }));
                        let a = on.civilizations().towns()[0];
                        let b = control.civilizations().towns()[0];
                        assert_eq!((a.food + MIGRATION_FOOD, a.wood + MIGRATION_WOOD), (b.food, b.wood));
                        assert_eq!(a.residents, b.residents);
                        assert_eq!(on.civilizations().workers(), control.civilizations().workers());
                        assert_eq!(status.origin, fixture::HOME);
                        break Some(status);
                    }
                };
                let Some(lease) = lease else { continue };
                assert_eq!(&off.save()[..4], b"ABJ1");
                let active = live.save();
                fixture::assert_no_manual_launch(&active);
                assert_eq!(unsafe { ab_android_prepare_checkpoint(live.0) }, 0);
                let mut resumed = AbiWorld::reopen(&active);
                assert_eq!(resumed.save(), active);
                assert_eq!(resumed.owner().world.migration_status(), Some(lease));
                assert!(resumed.owner().world.civic_expansion());

                let dist = |a: (u16, u16), b: (u16, u16)| a.0.abs_diff(b.0) + a.1.abs_diff(b.1);
                let mut previous = lease.origin;
                let mut walked = 0;
                assert!(dist(lease.origin, lease.destination) >= 6);
                for _ in 0..20 {
                    if live.owner().world.tick() % 2 == 0 {
                        renew(&mut live, pattern);
                        renew(&mut resumed, pattern);
                    }
                    assert_eq!(live.action(0, 0., 0.), 1);
                    assert_eq!(resumed.action(0, 0., 0.), 1);
                    let a = &live.owner().world;
                    let b = &resumed.owner().world;
                    assert_eq!(a.canonical_bytes().unwrap(), b.canonical_bytes().unwrap());
                    let civ = a.civilizations();
                    let traveler = civ.workers().iter().find(|w| w.id == lease.worker_id).unwrap();
                    let position = (traveler.x, traveler.y);
                    let moved = dist(previous, position);
                    assert!(moved <= 1);
                    walked += moved;
                    if civ.towns().len() == 2 {
                        let daughter = civ.towns()[1];
                        assert_eq!(traveler.town, daughter.id);
                        assert_eq!((daughter.x, daughter.y), lease.destination);
                        assert_eq!((daughter.culture, daughter.residents), (Culture::Stonekin, 1));
                        assert!(walked >= dist(lease.origin, lease.destination));
                        let terminal_state = a.canonical_bytes().unwrap();
                        let terminal = live.save();
                        fixture::assert_no_manual_launch(&terminal);
                        assert_eq!(resumed.save(), terminal);
                        let mut reopened = AbiWorld::reopen(&terminal);
                        assert_eq!(reopened.save(), terminal);
                        assert_eq!(reopened.owner().world.canonical_bytes().unwrap(), terminal_state);
                        return;
                    }
                    assert_eq!(traveler.town, lease.town_id);
                    previous = position;
                }
                panic!("naturally launched lease did not arrive");
            }
            panic!("none of the shared native husbandry rhythms yielded a civic proposal");
        }
    }

    #[test]
    fn explicit_survey_returns_background_projection_without_world_changes() {
        let p = ab_android_create(4507, 0, false);
        assert!(!p.is_null());
        unsafe {
            let (token, before, world) = {
                let host = own(p).unwrap();
                set_inspection(host, 4, 17);
                (inspected_token([4,17]), host.journal.encode(), host.world.canonical_bytes().unwrap())
            };
            let mut out = [0; 768];
            let call = |token, id, begin, out: &mut [u8]| {
                ab_android_survey(p, token, id, 0, 7, begin, out.as_mut_ptr(), out.len())
            };
            assert_eq!(call(token + 1, 1, true, &mut out), 0);
            assert_eq!(call(token, 1, true, &mut out), 1);
            assert_eq!(out[0], 1);
            let start = std::time::Instant::now();
            loop {
                let len = call(token, 1, false, &mut out);
                if len > 1 && out[0] == 2 {
                    let report = std::str::from_utf8(&out[1..len]).unwrap();
                    assert!(report.contains("Seed geology projection"));
                    assert!(report.contains("does not locate mineable ore"));
                    break;
                }
                assert_eq!((len, out[0]), (1,1));
                assert!(start.elapsed() < std::time::Duration::from_secs(10));
                thread::sleep(std::time::Duration::from_millis(1));
            }
            let host = own(p).unwrap();
            assert_eq!(host.journal.encode(), before);
            assert_eq!(host.world.canonical_bytes().unwrap(), world);
            ab_android_destroy(p);
        }
    }

    #[test]
    fn politics_lens_shows_real_claims_and_relations_without_journal_changes() {
        let prepared = ab_android_create_sized(3, 6, false, 32);
        assert!(!prepared.is_null());
        let empty = ab_android_create(3, 3, false);
        assert!(!empty.is_null());
        unsafe {
            let (journal, state, tick) = {
                let host = own(prepared).unwrap();
                assert_eq!(host.world.civilizations().towns().len(), 2);
                assert_eq!(
                    host.world.civilizations().accord(1, 2),
                    Some(aetherbox::civilizations::Accord::Alliance)
                );
                (host.journal.encode(), host.world.canonical_bytes().unwrap(), host.world.tick())
            };
            let frame = |p, pane| {
                let host = own(p).unwrap();
                let camera = *host.camera(pane);
                host.ui.frame(&host.world, &host.atlas, camera, pane)
            };
            for pane in [[640, 640], [1010, 2048], [2048, 1975]] {
                for host in [prepared, empty] {
                    assert_eq!(ab_android_action(host, u32::from(pane[0]), u32::from(pane[1]), 4, 0., 0., 1.), 1);
                }
                let select = |host, mode| {
                    ab_android_action(host, u32::from(pane[0]), u32::from(pane[1]), 10, 0., 0., mode)
                };
                assert_eq!(select(prepared, 0.), 1);
                let off = frame(prepared, pane);
                assert!(!off.is_empty());
                assert_eq!(select(prepared, 1.), 1);
                let claims = frame(prepared, pane);
                assert!(claims.len() > off.len());
                assert_eq!(select(prepared, 2.), 1);
                let relations = frame(prepared, pane);
                assert!(relations.len() > off.len());
                assert_ne!(claims, relations);
                assert_eq!(select(prepared, 3.), 1);
                let combined = frame(prepared, pane);
                assert_eq!(combined.len(), claims.len() + relations.len() - off.len());
                assert!(combined.len() <= MAX_QUADS);
                for invalid in [1.5, -1.0, 4.0, f32::NAN] {
                    assert_eq!(select(prepared, invalid), 0);
                    assert_eq!(frame(prepared, pane), combined);
                }
                assert_eq!(select(prepared, 0.), 1);
                assert_eq!(frame(prepared, pane), off);
                assert_eq!(select(empty, 0.), 1);
                let no_towns = frame(empty, pane);
                assert_eq!(select(empty, 3.), 1);
                assert_eq!(frame(empty, pane), no_towns);
            }
            let host = own(prepared).unwrap();
            assert_eq!(host.world.tick(), tick);
            assert_eq!(host.world.canonical_bytes().unwrap(), state);
            assert_eq!(host.journal.encode(), journal);
            ab_android_destroy(prepared);
            ab_android_destroy(empty);
        }
    }

    #[test]
    fn harbor_pact_selector_builds_an_ordinary_paused_world_without_replacing_another() {
        use aetherbox::civilizations::VoyagePurpose;
        let other=ab_android_create(7,3,false);
        assert!(!other.is_null());
        unsafe {
            let before=own(other).unwrap().journal.encode();
            assert!(ab_android_create_sized(3,6,false,64).is_null());
            assert!(ab_android_create_sized(7,6,false,32).is_null());
            assert!(ab_android_create_sized(3,6,true,32).is_null());
            let scenario=ab_android_create_sized(3,6,false,32);
            assert!(!scenario.is_null());
            let native=own(scenario).unwrap();
            let save=native.journal.encode();
            assert_eq!(native.world.seed(),3);
            assert_eq!(native.world.side(),32);
            assert_eq!(save[14],Preset::BoxWorld as u8);
            assert_eq!(native.world.voyage_preview(1,2,VoyagePurpose::Supply).blocker,None);
            assert!(native.world.civilizations().voyages().is_empty());
            let (_, cold)=Journal::reopen(&save).unwrap();
            assert_eq!(cold.canonical_bytes().unwrap(),native.world.canonical_bytes().unwrap());
            assert_eq!(own(other).unwrap().journal.encode(),before);
            ab_android_destroy(scenario);
            ab_android_destroy(other);
        }
    }

    #[test]
    fn wildsong_selector_opens_live_ring_with_original_wire_preset() {
        let previous=ab_android_create(7,3,false);
        assert!(!previous.is_null());
        unsafe {
            let prior=own(previous).unwrap().journal.encode();
            assert!(ab_android_create_sized(4507,7,true,64).is_null());
            assert!(ab_android_create_sized(3,7,false,64).is_null());
            assert!(ab_android_create_sized(4507,7,false,32).is_null());
            let result=ab_android_create_sized(4507,7,false,64);
            assert!(!result.is_null());
            let host=own(result).unwrap();
            let save=host.journal.encode();
            assert_eq!(save[14],Preset::Ring as u8);
            assert_eq!(host.world.tick(),0);
            assert_eq!(host.world.bestiary().individuals().len(),5);
            assert_eq!(host.world.field().unwrap().individuals().len(),2);
            let (_,cold)=Journal::reopen(&save).unwrap();
            assert_eq!(cold.canonical_bytes().unwrap(),host.world.canonical_bytes().unwrap());
            assert_eq!(own(previous).unwrap().journal.encode(),prior);
            ab_android_destroy(result);
            ab_android_destroy(previous);
        }
    }

    #[test]
    fn dominion_biomes_cover_unclaimed_worlds_and_follow_paused_edits() {
        for side in [64, 256] {
            let raw = ab_android_create_sized(9181, 0x2509, false, side);
            assert!(!raw.is_null());
            unsafe {
                let h = own(raw).unwrap();
                assert!(h.world.civilizations().towns().is_empty());
                let before = chart::biomes(&h.world).unwrap();
                let offset = 16 + 17 * side as usize + 3;
                assert_ne!(before[offset], 8);
                h.journal.commit(&mut h.world, Command::Terrain {
                    x: 3, y: 17, tool: aetherbox::Tool::Lava,
                }).unwrap();
                let journal = h.journal.encode();
                let canonical = h.world.canonical_bytes().unwrap();
                let size = ab_android_prepare_export(raw, 18);
                assert_eq!(size, 16 + (side * side) as usize);
                let mut bytes = vec![0; size];
                assert_eq!(ab_android_take_export(raw, bytes.as_mut_ptr(), size), size);
                assert_eq!(&bytes[..4], b"BIO1");
                assert_eq!(&bytes[4..8], &side.to_le_bytes());
                assert_eq!(&bytes[8..16], &0u64.to_le_bytes());
                assert_eq!(bytes[offset], 8);
                assert!(bytes[16..].iter().all(|&b| b <= 8));
                let h = own(raw).unwrap();
                assert_eq!(h.journal.encode(), journal);
                assert_eq!(h.world.canonical_bytes().unwrap(), canonical);
                for pane in [[420, 810], [1024, 768]] {
                    h.chart.project(Camera::explore(h.world.side(), pane), pane);
                    let lens = h.chart.lens(&h.world, &h.ui);
                    assert_eq!(lens.len(), 44);
                    let bounds: Vec<_> = lens[28..].chunks_exact(4)
                        .map(|word| f32::from_le_bytes(word.try_into().unwrap())).collect();
                    assert!(bounds.iter().all(|v| (0.0..=1.0).contains(v)));
                    assert!(bounds[0] < bounds[2] && bounds[1] < bounds[3]);
                }
                let (_, replay) = Journal::reopen(&journal).unwrap();
                assert_eq!(chart::biomes(&replay).unwrap(), bytes);
                if let Ok(dir) = std::env::var("AETHERBOX_MAP_TEST_OUTPUT") {
                    std::fs::write(std::path::Path::new(&dir).join(format!("biomes-{side}.bin")), bytes).unwrap();
                }
                ab_android_destroy(raw);
            }
        }
    }

    #[test]
    fn dominion_chart_tracks_a_real_campaign_between_human_kingdoms() {
        let mut j = Journal::new_dominion(9181, Preset::Watershed, 64, false, true).unwrap();
        let mut w = World::new_dominion(9181, Preset::Watershed, 64, false, true).unwrap();
        for (x,y) in [(31,33),(34,29),(28,29),(33,23)] {
            j.commit(&mut w, Command::Found {
                x, y, culture: aetherbox::civilizations::Culture::Dawnfolk,
            }).unwrap();
        }
        for _ in 0..320 {
            j.advance(&mut w).unwrap();
            if !w.civilizations().campaigns().is_empty() { break; }
        }
        let order = &w.civilizations().campaigns()[0];
        let bytes = j.encode();
        unsafe {
            let raw = ab_android_reopen(bytes.as_ptr(), bytes.len());
            let h = own(raw).unwrap();
            let packet = chart::snapshot(h).unwrap();
            if let Ok(dir) = std::env::var("AETHERBOX_MAP_TEST_OUTPUT") {
                let folder = std::path::Path::new(&dir);
                std::fs::write(folder.join("campaign.bin"), packet).unwrap();
                let expected = format!("{} {} {} {} {} {} {}", order.origin, order.target,
                    order.roster.len(), order.objective.0, order.objective.1, order.food,
                    order.cause as u8);
                std::fs::write(folder.join("campaign.txt"), expected).unwrap();
            }
            assert_eq!(h.journal.encode(), bytes);
            ab_android_destroy(raw);
        }
    }

    #[test]
    fn dominion_circle_readout_is_opt_in_and_cannot_awaken_the_gods() {
        let raw = ab_android_create_sized(9181, 0x2709, false, 64);
        assert!(!raw.is_null());
        unsafe {
            let host = own(raw).unwrap();
            let quiet = chart::religions(host).unwrap();
            assert!(!host.pantheon.listening());
            assert_eq!(&quiet[..4], b"REL1");
            assert!(host.pantheon.set_listening(&host.world, true));
            for _ in 0..8 {
                host.journal.advance(&mut host.world).unwrap();
                host.pantheon.observe(&mut host.world, &mut host.journal);
            }
            let saved = host.journal.encode();
            let account = host.pantheon.account(&host.world);
            assert!(!host.pantheon.map_circles(&host.world).is_empty());
            let active = chart::religions(host).unwrap();
            assert_eq!(&active[..4], b"REL1");
            assert_eq!(saved, host.journal.encode());
            assert_eq!(account, host.pantheon.account(&host.world));
            if let Ok(dir) = std::env::var("AETHERBOX_MAP_TEST_OUTPUT") {
                let dir = std::path::Path::new(&dir);
                std::fs::write(dir.join("quiet.bin"), quiet).unwrap();
                std::fs::write(dir.join("circles.bin"), active).unwrap();
            }
            ab_android_destroy(raw);
        }
    }

    #[test]
    fn dominion_chart_includes_goblin_families() {
        let raw = ab_android_create_sized(9181, 0x2f09, false, 64);
        assert!(!raw.is_null());
        unsafe {
            let h = own(raw).unwrap();
            let found = Command::Found {
                culture: aetherbox::civilizations::Culture::Rivetkin,
                x: 31,
                y: 33,
            };
            h.journal.commit(&mut h.world, found).unwrap();
            let journal = h.journal.encode();
            let packet = chart::snapshot(h).unwrap();
            assert_eq!(&packet[8..12], &5u32.to_le_bytes());
            if let Ok(dir) = std::env::var("AETHERBOX_MAP_TEST_OUTPUT") {
                std::fs::write(std::path::Path::new(&dir).join("goblin.bin"), packet).unwrap();
            }
            assert_eq!(h.journal.encode(), journal);
            ab_android_destroy(raw);
        }
    }

    #[test]
    fn dominion_picker_maps_real_towns_and_preserves_both_laws() {
        for (bits, code, independent) in [(0x2709, 0xa1, true),(0x6709, 0xb1, false),
            (0x2f09,0xe1,true),(0x6f09,0xf1,false),(0x3d09,0xe1,true)] {
            let raw=ab_android_create_sized(9181,bits,false,64);
            assert!(!raw.is_null(), "rejected {bits:x}");
            unsafe {
                let h=own(raw).unwrap();
                let w=&h.world;
                assert_eq!(w.independent_civilizations(),independent);
                let towns=w.civilizations().towns();
                assert_eq!(towns.len(),4);
                let species:std::collections::BTreeSet<_>=towns.iter()
                    .filter_map(|t|w.town_lineage(t.id)).collect();
                assert_eq!(species.len(),4);
                for a in w.civilizations().workers() {
                    assert_eq!(w.town_lineage(a.town),w.lineage(a.id));
                }
                let encoded=h.journal.encode();
                assert_eq!(encoded[15],code);
                let (_,replay)=Journal::reopen(&encoded).unwrap();
                assert_eq!(w.canonical_bytes().unwrap(),replay.canonical_bytes().unwrap());
                let packet=chart::snapshot(h).unwrap();
                assert_eq!(&packet[..4],&0x444f4d32u32.to_le_bytes());
                assert_eq!(&packet[8..12],&4u32.to_le_bytes());
                if let Ok(dir)=std::env::var("AETHERBOX_MAP_TEST_OUTPUT"){
                    std::fs::write(std::path::Path::new(&dir).join(format!("map-{bits:x}.bin")),packet).unwrap();
                }
                assert_eq!(h.journal.encode(),encoded);
                ab_android_destroy(raw);
            }
        }
        for bad in [0x2109,0x4709,0x2609,0x8709] {
            assert!(ab_android_create_sized(9181,bad,false,64).is_null());
        }
    }

    #[test]
    fn everbloom_picker_is_exclusive_and_reopens_as_a_peaceful_world() {
        for mask in [0x800, FRONTIER_FLAG, RULESET_V020_FLAG, 0x200, 1, 0x4000, 0x8000] {
            assert!(ab_android_create_sized(9181, EVERBLOOM_START ^ mask, false, 64).is_null());
        }
        assert!(ab_android_create_sized(9181, EVERBLOOM_START, true, 64).is_null());
        assert!(ab_android_create_sized(9181, EVERBLOOM_START, false, 32).is_null());
        let owner = ab_android_create_sized(9181, 0x1d09, false, 64);
        assert!(!owner.is_null());
        unsafe {
            let host = own(owner).unwrap();
            assert_eq!(host.world.tick(), 0);
            assert_eq!(host.world.civilizations().towns().len(), 4);
            let bytes = host.journal.encode();
            let (journal, reopened) = Journal::reopen(&bytes).unwrap();
            assert!(reopened.civic_expansion() && reopened.civilizations().peaceful());
            assert_eq!(journal.encode(), bytes);
            assert_eq!(host.world.canonical_bytes().unwrap(), reopened.canonical_bytes().unwrap());
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn frontier_sizes_open_and_replay_with_the_same_towns() {
        for side in [64,96,128,256] {
            let p=ab_android_create_sized(9181,0x709,false,side);
            assert!(!p.is_null(),"Frontier size {side}");
            unsafe {
                let host=own(p).unwrap();
                assert!(host.world.is_frontier() && host.world.civic_expansion());
                assert!(host.world.civilizations().towns().len()>=2);
                for _ in 0..3 { host.journal.advance(&mut host.world).unwrap(); }
                let saved=host.journal.encode();
                assert_eq!(&saved[..4],b"ABJF");
                let (j,w)=Journal::reopen(&saved).unwrap();
                assert_eq!(j.encode(),saved);
                assert_eq!(w.canonical_bytes().unwrap(),host.world.canonical_bytes().unwrap());
                assert_eq!(w.side() as u32,side);
                assert!(w.is_frontier() && w.civic_expansion());
                ab_android_destroy(p);
            }
        }
        assert!(ab_android_create_sized(9181,0x409,false,64).is_null());
        assert!(ab_android_create_sized(9181,0x709,true,64).is_null());
    }

    #[test]
    fn android_selected_sizes_keep_exact_world_and_journal_identity() {
        let seed = u64::MAX - 8;
        let preset = 3; // Box World
        let old = ab_android_create(seed, preset, false);
        assert!(!old.is_null());
        unsafe {
            let before=own(old).unwrap().world.canonical_bytes().unwrap();
            let before_abj=own(old).unwrap().journal.encode();
            assert_eq!(own(old).unwrap().world.side(),64);
            for bad in [0,32,63,65,95,97,127,129,256,u32::MAX] {
                assert!(ab_android_create_sized(seed, preset, false, bad).is_null());
            }
            assert_eq!(own(old).unwrap().world.canonical_bytes().unwrap(),before);
            assert_eq!(own(old).unwrap().journal.encode(),before_abj);
            for side in [64,96,128] {
                let created=ab_android_create_sized(seed,preset,false,side);
                assert!(!created.is_null(),"size {side} rejected");
                assert_eq!(ab_android_action(created,320,480,0,0.,0.,1.),1);
                let host=own(created).unwrap();
                let bytes=host.journal.encode();
                assert_eq!(&bytes[4..12],&seed.to_le_bytes());
                assert_eq!(&bytes[12..14],&(side as u16).to_le_bytes());
                assert_eq!(bytes[14],preset as u8);
                assert_eq!(host.journal.replay_ticks_remaining(),
                    (aetherbox::journal::MAX_CELL_STEPS/(u64::from(side)*u64::from(side))).min(aetherbox::journal::MAX_TICK)-1);
                let reopened=ab_android_reopen(bytes.as_ptr(),bytes.len());
                assert!(!reopened.is_null());
                let cold=own(reopened).unwrap();
                assert_eq!(cold.world.seed(),seed);
                assert_eq!(cold.world.side(),side as u16);
                assert_eq!(cold.journal.encode(),bytes);
                assert_eq!(cold.world.canonical_bytes().unwrap(),host.world.canonical_bytes().unwrap());
                ab_android_destroy(reopened);
                ab_android_destroy(created);
            }
            ab_android_destroy(old);
        }
    }

    #[test]
    fn authenticated_local_abi_candidate_matches_replay_and_does_not_overwrite_source() {
        let owner = ab_android_create(4507, 0, true);
        assert!(!owner.is_null());
        unsafe {
            let host = own(owner).unwrap();
            host.journal.advance(&mut host.world).unwrap();
            let before = host.world.canonical_bytes().unwrap();
            let journal = host.journal.encode();
            let len = ab_android_prepare_checkpoint(owner);
            assert!(len > 12);
            let mut payload = vec![0; len];
            assert_eq!(ab_android_take_checkpoint(owner, payload.as_mut_ptr(), len), len);
            assert_eq!(ab_android_take_checkpoint(owner, payload.as_mut_ptr(), len), 0);
            let candidate = ab_android_reopen_local(journal.as_ptr(), journal.len(), payload.as_ptr(), len);
            assert!(!candidate.is_null());
            let cold = own(candidate).unwrap();
            assert_eq!(cold.world.canonical_bytes().unwrap(), before);
            assert_eq!(cold.journal.encode(), journal);
            assert!(ab_android_reopen_local(journal.as_ptr(), journal.len()-1, payload.as_ptr(), len).is_null());
            payload[0] ^= 1;
            assert!(ab_android_reopen_local(journal.as_ptr(), journal.len(), payload.as_ptr(), len).is_null());
            assert_eq!(own(owner).unwrap().world.canonical_bytes().unwrap(), before);
            ab_android_destroy(candidate);
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn android_score_worker_matches_continuous_engine_and_does_not_touch_world() {
        let owner=ab_android_create(4507,0,false);
        assert!(!owner.is_null());
        let (before,journal,frame)=unsafe {
            let host=own(owner).unwrap();
            (host.world.canonical_bytes().unwrap(),host.journal.encode(),choir_stream::observe(&host.world))
        };
        unsafe { assert!(ab_android_score_observe(owner,17)); }
        std::thread::spawn(move || {
            let mut direct=ChoirStream::new(4507);
            let mut actual=[0.;SCORE_SAMPLES];
            let mut expected=actual;
            unsafe {
                assert!(!ab_android_score_pcm(16,actual.as_mut_ptr(),actual.len()));
                assert!(!ab_android_score_pcm(17,actual.as_mut_ptr(),actual.len()-2));
                for _ in 0..2 {
                    assert!(ab_android_score_pcm(17,actual.as_mut_ptr(),actual.len()));
                    direct.render(&frame,&mut expected,true).unwrap();
                    assert_eq!(actual,expected);
                    assert!(actual.iter().any(|v| v.abs()>0.001));
                }
            }
        }).join().unwrap();
        unsafe {
            let host=own(owner).unwrap();
            assert_eq!(host.world.canonical_bytes().unwrap(),before);
            assert_eq!(host.journal.encode(),journal);
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn android_replay_ceiling_does_not_step_or_change_a_populated_session() {
        let owner=ab_android_create(4507,0,true);
        assert!(!owner.is_null());
        unsafe {
            let host=own(owner).unwrap();
            assert!(host.world.population().is_some());
            let before=host.world.canonical_bytes().unwrap();
            let journal=host.journal.encode();
            // Inject the zero remaining budget into the very same gate used by
            // op 0; no 16k-step fixture and no test-only mutation of either model.
            let mut called=false;
            assert_eq!(step_status(0,|| {
                called=true;
                host.journal.advance(&mut host.world).is_ok()
            }),STEP_REPLAY_CEILING);
            assert!(!called);
            assert_eq!(host.world.canonical_bytes().unwrap(),before);
            assert_eq!(host.journal.encode(),journal);
            assert_eq!(step_status(1,||false),STEP_REFUSED);
            assert_eq!(step_status(1,||true),1);
            ab_android_destroy(owner);
        }
    }

    /// Use the player's own founder placement and action interface. Outcomes
    /// are observations, never required victories or scripted interventions.
    #[test]
    #[ignore = "multi-seed native Android player survey"]
    fn unanswered_petitions_in_ordinary_living_worlds() {
        for seed in [9181, 7433, 584, 42, 1003, 2106, 9182, 2201] {
            let owner=ab_android_create_sized(seed,FRONTIER_FLAG|RULESET_V020_FLAG|0x200|9,false,64);
            if owner.is_null() {
                println!("seed {seed} could not establish a living world");
                continue;
            }
            unsafe {
                let step=|op,val| ab_android_action(owner,720,1440,op,0.,0.,val);
                assert_eq!(step(17,1.),1);
                let mut previous=0;
                for _ in 0..640 {
                    assert_eq!(step(0,1.),1);
                    let host=own(owner).unwrap();
                    let tick=host.world.tick();
                    if tick%4!=0 {continue;}
                    let report=host.pantheon.account(&host.world);
                    for line in report.lines().filter(|l|l.starts_with(&format!("Tick {tick} ·"))) {
                        println!("seed {seed} {line}");
                        previous+=1;
                    }
                }
                let host=own(owner).unwrap();
                let data=host.journal.encode();
                let snapshot=host.world.canonical_bytes().unwrap();
                let count=host.world.civilizations().workers().len();
                let towns=host.world.civilizations().towns().len();
                ab_android_destroy(owner);
                let recovered=ab_android_reopen(data.as_ptr(),data.len());
                assert!(!recovered.is_null());
                let reopened=own(recovered).unwrap();
                assert_eq!(data,reopened.journal.encode());
                assert!(snapshot==reopened.world.canonical_bytes().unwrap(),"seed {seed}");
                ab_android_destroy(recovered);
                println!("REPLAY OK seed {seed} residents {count} towns {towns} events {previous}");
            }
        }
    }

    #[test]
    fn honored_resident_can_be_followed_without_changing_a_save(){
        let owner=ab_android_create_sized(9181,FRONTIER_FLAG|RULESET_V020_FLAG|0x200|9,false,64);
        assert!(!owner.is_null());
        unsafe{
            let step=|op,val|ab_android_action(owner,720,1440,op,0.,0.,val);
            let mut n=0;
            for _ in 0..48 {
                assert_eq!(step(0,1.),1);
                n=ab_android_prepare_export(owner,14);
                if n>0 {break;}
            }
            assert!((1..=32768).contains(&n));
            let before=own(owner).unwrap().journal.encode();
            let mut data=vec![0;n];
            assert_eq!(ab_android_take_export(owner,data.as_mut_ptr(),n),n);
            let rows=std::str::from_utf8(&data).unwrap();
            let mut first=rows.lines().next().unwrap().split('|');
            let id=first.next().unwrap().parse::<u32>().unwrap();
            assert!(!first.next().unwrap().is_empty());
            let deed=first.next().unwrap();
            assert!(deed.contains("at tick "));
            assert!(first.next().is_none());
            assert_eq!(step(12,-(id as f32)),1);
            let h=own(owner).unwrap();
            let [x,y]=h.follow_position(InspectionSubject::Worker(id)).unwrap();
            let detail=inspection_subject(&h.world,x,y,Some(InspectionSubject::Worker(id))).unwrap();
            assert!(detail.contains(deed));
            assert_eq!(h.journal.encode(),before);
            ab_android_destroy(owner);
        }
    }
    #[test]
    fn follow_circle_speaker_uses_the_real_camera_and_keeps_the_journal(){
        let owner=ab_android_create_sized(9181,FRONTIER_FLAG|RULESET_V020_FLAG|0x200|9,false,64);
        assert!(!owner.is_null());
        unsafe {
            assert_eq!(ab_android_prepare_export(owner,13),0);
            let step=|op,val|ab_android_action(owner,720,1440,op,0.,0.,val);
            assert_eq!(step(17,1.),1);
            for _ in 0..40{assert_eq!(step(0,1.),1);}
            let before=own(owner).unwrap().journal.encode();
            let n=ab_android_prepare_export(owner,13);
            assert!((1..=32768).contains(&n));
            let mut data=vec![0;n];
            assert_eq!(ab_android_take_export(owner,data.as_mut_ptr(),n),n);
            let list=String::from_utf8(data).unwrap();
            let names=list.lines().collect::<Vec<_>>();
            assert!(!names.is_empty()&&names.len()<=48);
            for line in names{
                let parts=line.split('|').collect::<Vec<_>>();
                assert_eq!(parts.len(),3);
                let id=parts[0].parse::<u32>().unwrap();
                assert!(!parts[1].is_empty()&&parts[2].contains("witness"));
                assert_eq!(step(12,-(id as f32)),1);
                let h=own(owner).unwrap();
                assert!(matches!(h.following,Some(InspectionSubject::Worker(x)) if x==id));
                assert!(h.follow_position(h.following.unwrap()).is_some());
            }
            assert_eq!(own(owner).unwrap().journal.encode(),before);
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn pantheon_session_enters_and_leaves_through_the_live_player(){
        let owner=ab_android_create_sized(9181,FRONTIER_FLAG|RULESET_V020_FLAG|0x200|9,false,64);
        assert!(!owner.is_null());
        unsafe {
            let step=|op,val|ab_android_action(owner,720,1440,op,0.,0.,val);
            assert_eq!(step(17,1.),1);
            for _ in 0..40{assert_eq!(step(0,1.),1);}
            let size=ab_android_prepare_export(owner,12);
            assert!((1..=32768).contains(&size));
            let mut bytes=vec![0;size];
            assert_eq!(ab_android_take_export(owner,bytes.as_mut_ptr(),size),size);
            let text=String::from_utf8(bytes).unwrap();
            assert!(text.starts_with("Awake") && text.contains("Local circles"));
            assert_eq!(step(17,0.),1);
            let journal=own(owner).unwrap().journal.encode();
            let restored=ab_android_reopen(journal.as_ptr(),journal.len());
            assert!(!restored.is_null());
            assert!(!own(restored).unwrap().pantheon.listening());
            assert!(own(owner).unwrap().world.canonical_bytes().unwrap()==own(restored).unwrap().world.canonical_bytes().unwrap());
            ab_android_destroy(restored);
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn android_chronicle_and_history_export_real_receipts_read_only() {
        use aetherbox::civilizations::Culture;
        let owner=ab_android_create(4507,0,false);
        assert!(!owner.is_null());
        unsafe {
            let host=own(owner).unwrap();
            let (x,y)=(0..host.world.side())
                .flat_map(|x| (0..host.world.side()).map(move |y|(x,y)))
                .find(|&(x,y)|host.world.cell(x,y).is_some_and(|c|
                    c.water_mu<=32&&c.lava_mu==0&&c.material.is_solid()&&!c.burning
                    &&c.temp_d10<=Culture::Dawnfolk.traits().heat_limit)).unwrap();
            assert!(matches!(host.journal.commit(&mut host.world,
                Command::Found{x,y,culture:Culture::Dawnfolk}).unwrap(),Receipt::Found(_)));
            host.journal.advance(&mut host.world).unwrap();
            let before=host.world.canonical_bytes().unwrap();
            let journal=host.journal.encode();
            for kind in [CHRONICLE_TEXT,HISTORY_CSV] {
                let size=ab_android_prepare_export(owner,kind);
                assert!((1..=CHRONICLE_BYTES).contains(&size));
                let mut bytes=vec![0;size];
                assert_eq!(ab_android_take_export(owner,bytes.as_mut_ptr(),size),size);
                assert_eq!(ab_android_take_export(owner,bytes.as_mut_ptr(),size),0);
                let text=String::from_utf8(bytes).unwrap();
                if kind==CHRONICLE_TEXT {
                    assert!(text.starts_with("Seed 4507  |  Snapshot tick 1"));
                    assert!(text.contains("founded | town 1"));
                    assert!(text.contains("Replay ticks remaining: 16383"));
                } else {
                    assert!(text.starts_with("tick,source,kind,receipt\n"));
                    assert!(text.contains(",founded,"));
                }
            }
            let host=own(owner).unwrap();
            assert_eq!(host.world.canonical_bytes().unwrap(),before);
            assert_eq!(host.journal.encode(),journal);
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn android_ambience_audition_is_bounded_single_use_and_worker_safe() {
        let owner=ab_android_create(4507,0,false);
        assert!(!owner.is_null());
        let (before,ticket)=unsafe {
            let first=ab_android_ambience_ticket(owner);
            if first == 0 {
                let host=own(owner).unwrap();
                let (kind,x,y)=(0..host.world.side())
                    .flat_map(|y| (0..host.world.side()).map(move |x|(x,y)))
                    .find_map(|(x,y)| {
                        let cell=host.world.cell(x,y)?;
                        aetherbox::bestiary::Kind::ALL.into_iter().find(|k|k.suitable(cell))
                            .map(|kind|(kind,x,y))
                    }).unwrap();
                host.journal.commit(&mut host.world,Command::Spawn{kind,x,y}).unwrap();
            }
            let before=own(owner).unwrap().world.canonical_bytes().unwrap();
            (before,if first==0 {ab_android_ambience_ticket(owner)} else {first})
        };
        assert_ne!(ticket,0);
        std::thread::spawn(move || {
            let mut out=vec![0.;AUDITION_SAMPLES];
            unsafe {
                assert_eq!(ab_android_ambience_pcm(ticket+1,out.as_mut_ptr(),out.len()),0);
                assert_eq!(ab_android_ambience_pcm(ticket,out.as_mut_ptr(),out.len()-1),0);
                assert_eq!(ab_android_ambience_pcm(ticket,out.as_mut_ptr(),out.len()),out.len());
                assert!(out.iter().all(|x| x.is_finite() && x.abs()<=1.));
                assert!(out.iter().any(|x| x.abs()>0.0001));
                assert_eq!(&out[out.len()-2..], &[0.,0.]);
                assert_eq!(ab_android_ambience_pcm(ticket,out.as_mut_ptr(),out.len()),0);
            }
        }).join().unwrap();
        unsafe {
            assert_eq!(own(owner).unwrap().world.canonical_bytes().unwrap(),before);
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn android_specimen_pages_use_scene_texture_and_fixed_poses_without_mutating_world() {
        let owner=ab_android_create(4507,0,false);
        assert!(!owner.is_null());
        unsafe {
            assert_eq!(ab_android_action(owner,320,480,0,0.,0.,1.),1);
            let before=own(owner).unwrap().world.canonical_bytes().unwrap();
            let mut texture=vec![0u8;GALLERY_PAGE_BYTES];
            assert_eq!(ab_android_gallery_atlas(texture.as_mut_ptr(),texture.len()-1),0);
            assert_eq!(ab_android_gallery_atlas(texture.as_mut_ptr(),texture.len()),GALLERY_PAGE_BYTES);
            assert!(texture.chunks_exact(4).any(|px|px[3]>0));
            let mut repeated=vec![0u8;GALLERY_PAGE_BYTES];
            assert_eq!(ab_android_gallery_atlas(repeated.as_mut_ptr(),repeated.len()),GALLERY_PAGE_BYTES);
            assert_eq!(texture,repeated);
            let mut f=vec![0.;GALLERY_QUADS*16];
            let mut flags=vec![-1;GALLERY_QUADS];
            let mut last=vec![];
            for phase in 0..4 {
                let n=ab_android_gallery_frame(320,480,phase,f.as_mut_ptr(),flags.as_mut_ptr(),GALLERY_QUADS);
                assert_eq!(n,103);
                assert_eq!(flags[..n].iter().filter(|&&f|f==4).count(),51);
                assert!(flags[..n].iter().all(|&f|f==0||f==4));
                let mut poses=vec![];
                for (quad,flag) in f[..n*16].chunks_exact(16).zip(flags[..n].iter()) {
                    assert!(quad.iter().all(|v|v.is_finite()));
                    assert!(quad[0]>=0. && quad[1]>=0. && quad[2]<=320. && quad[3]<=480.);
                    if *flag==4 {
                        assert!(quad[4..8].iter().all(|v|(0.0..=1.0).contains(v)));
                        poses.push(quad[4..8].to_vec());
                    }
                }
                assert_ne!(last,poses);
                last=poses;
            }
            assert_eq!(ab_android_gallery_frame(320,480,4,f.as_mut_ptr(),flags.as_mut_ptr(),GALLERY_QUADS),0);
            assert_eq!(before,own(owner).unwrap().world.canonical_bytes().unwrap());
            assert_eq!(ab_android_tick(owner),1);
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn frontier_inspector_separates_body_from_culture_and_keeps_legacy_reports_intact(){
        let mut w=World::new_frontier(9181,Preset::Watershed,64).unwrap();
        let mut j=Journal::new_frontier(9181,Preset::Watershed,64).unwrap();
        assert!(landfall::settle(&mut w,&mut j));
        let data=j.encode();
        let before=w.canonical_bytes().unwrap();
        for a in w.civilizations().workers() {
            let kind=w.lineage(a.id).unwrap();
            let detail=inspection_subject(&w,a.x,a.y,Some(InspectionSubject::Worker(a.id))).unwrap();
            assert!(detail.contains(kind.name()) && detail.contains(" culture"));
            assert!(detail.len()<=INSPECTION_CAPACITY);
        }
        let (_,cold)=Journal::reopen(&data).unwrap();
        for t in w.civilizations().towns(){
            let report=inspection(&w,t.x,t.y).unwrap();
            assert!(report.contains("Residents:"));
            assert_eq!(inspection(&cold,t.x,t.y).unwrap(),report);
        }
        assert!(before==w.canonical_bytes().unwrap());
    }

    #[test]
    fn vacant_halls_stay_findable_without_inflating_the_live_census() {
        const SEED: u64 = 13_762_283_057_876_645_407;
        for (flags, empty) in [(0x270b, 1), (0x270f, 3)] {
            let raw = ab_android_create_sized(SEED, flags, false, 64);
            assert!(!raw.is_null());
            // SAFETY: the newly created host is owned only by this test.
            let mut host = unsafe { Box::from_raw(raw) };
            let first = host.world.civilizations().towns()[0];
            let start = inspection(&host.world, first.x, first.y).unwrap();
            assert!(start.contains("Town sites worldwide · 6 inhabited · 0 vacant"));
            for _ in 0..160 {
                host.journal.advance(&mut host.world).unwrap();
            }
            let saved = host.journal.encode();
            let state = host.world.canonical_bytes().unwrap();
            let directory = host.directory();
            let census = census::summary(&host.world);
            assert_eq!(census.split_whitespace().count(), 20);
            assert!(census.split_whitespace().any(|field| field == "towns=7"));
            let (_, replay) = Journal::reopen(&saved).unwrap();
            for town in host.world.civilizations().towns() {
                let report = inspection(&host.world, town.x, town.y).unwrap();
                let name = host.world.town_name(town.id).unwrap();
                let key = format!("{}|{name}  ·  ", town.id);
                let row = directory.lines().find(|row| row.starts_with(&key)).unwrap();
                assert!(report.contains("Town sites worldwide · 7 inhabited · 1 vacant"));
                assert_eq!(report, inspection(&replay, town.x, town.y).unwrap());
                assert_eq!(row.contains("Vacant town site"), town.id == empty);
                if town.id == empty {
                    assert!(report.contains(&format!("Vacant town site · {name}")));
                    assert!(!row.contains("homes"));
                } else {
                    assert!(report.contains("Residents:"));
                    assert!(row.contains("residents"));
                }
            }
            assert_eq!(saved, host.journal.encode());
            assert!(state == host.world.canonical_bytes().unwrap());
        }
    }

    #[test]
    fn android_inspector_reads_rosters_and_never_changes_canonical_state() {
        use aetherbox::{bestiary::Kind, civilizations::Culture, exotics::Recipe};

        let owner=ab_android_create(4507,0,false);
        let colony=ab_android_create(4507,0,true);
        assert!(!owner.is_null()&&!colony.is_null());
        unsafe {
            let mut output=[0; INSPECTION_CAPACITY];
            assert_eq!(ab_android_inspector(owner,1,output.as_mut_ptr(),output.len()),0);
            let host=own(owner).unwrap();
            let barren=inspection(&host.world,0,0).unwrap();
            assert!(barren.contains("Terrain"));
            assert!(barren.contains("Snapshot tick 0") && barren.contains("Elevation:"));
            let side=host.world.side();
            let cells=|| (0..side).flat_map(move|y|(0..side).map(move|x|(x,y)));
            let (town_x,town_y)=cells().find(|&(x,y)|host.world.found(Culture::Dawnfolk,x,y).is_some()).unwrap();
            let town=inspection(&host.world,town_x,town_y).unwrap();
            assert!(town.contains("Town Dawnfolk #1")&&town.contains("Residents: 3"));
            assert!(town.contains("Reserves: food 18, wood 4, stone 4")&&town.contains("Workshop:"));
            assert!(town.contains("Next workshop: Sunreed Frames · Check at tick 8"));
            assert!(town.contains("Cost: food 6, wood 10, stone 3 · Food kept back: 7"));
            assert!(town.contains("Still needed: food 0, wood 6, stone 0"));
            assert!(town.contains("Worker #")&&town.contains("Actual job:")&&town.contains("CORTEX proposed intent:"));

            let (standard,x,y)=cells().find_map(|(x,y)|{
                let cell=host.world.cell(x,y)?;
                Kind::ALL.into_iter().find(|k|k.suitable(cell)).map(|k|(k,x,y))
            }).unwrap();
            let id=host.world.spawn(standard,x,y).unwrap();
            set_inspection(host,x,y);
            assert_eq!(host.selected_creature,Some(id));
            let before=host.world.canonical_bytes().unwrap();
            let token=ab_android_inspection(owner);
            assert!(token>0);
            let n=ab_android_inspector(owner,token,output.as_mut_ptr(),output.len());
            let report=std::str::from_utf8(&output[..n]).unwrap();
            assert!(report.contains(&format!("Bestiary · {} #{id}",standard.label())));
            assert!(report.contains("Age:")&&report.contains("Health:")&&report.contains("Energy:"));
            assert!(report.contains("Gait family:"));
            assert_eq!(ab_android_inspector(owner,token+1,output.as_mut_ptr(),output.len()),0);
            assert_eq!(ab_android_inspector(owner,token,output.as_mut_ptr(),4),0);
            assert_eq!(before,own(owner).unwrap().world.canonical_bytes().unwrap());
            let host=own(owner).unwrap();
            let (recipe,ex,ey)=cells().filter(|p|*p!=(x,y)).find_map(|(x,y)|{
                let cell=host.world.cell(x,y)?;
                Recipe::ALL.into_iter().find(|r|r.admits(cell)).map(|r|(r,x,y))
            }).unwrap();
            let eid=host.world.spawn_exotic(recipe,ex,ey).unwrap();
            let exotic=inspection(&host.world,ex,ey).unwrap();
            assert!(exotic.contains(&format!("Exotic · {} #{eid}",recipe.label())));
            assert!(exotic.contains("Gait family:"));

            let mass=own(colony).unwrap();
            let p=mass.world.population().unwrap();
            let actor=(0..6u8).flat_map(|ry|(0..6u8).map(move|rx|(rx,ry)))
                .find_map(|(rx,ry)|p.region_actors(rx,ry).and_then(|mut rows|rows.next())).unwrap();
            let column=inspection(&mass.world,actor.x,actor.y).unwrap();
            assert!(column.contains("Colony ·")&&column.contains("Health:")&&column.contains("Energy:"));
            ab_android_destroy(owner);
            ab_android_destroy(colony);
        }
    }

    #[test]
    fn refresh_tracks_exact_creature_but_preserves_the_original_tile_token() {
        use aetherbox::bestiary::Kind;
        let owner=ab_android_create(4507,3,false);
        assert!(!owner.is_null());
        unsafe {
            let world=own(owner).unwrap();
            let tracked=world.world.spawn(Kind::VerdantStag,24,26).unwrap();
            set_inspection(world,24,26);
            let token=inspected_token([24,26]);
            world.world.relocate(tracked,24,25).unwrap();
            let other=world.world.spawn(Kind::VerdantStag,24,26).unwrap();
            let exact=world.world.canonical_bytes().unwrap();
            let mut output=[0;INSPECTION_CAPACITY];
            let read=ab_android_inspector(owner,token,output.as_mut_ptr(),output.len());
            let report=std::str::from_utf8(&output[..read]).unwrap();
            assert!(report.starts_with("Tile 24, 25"));
            assert!(report.contains(&format!("Tracking specimen #{tracked}")));
            assert!(report.contains(&format!("Verdant Stag #{tracked}")));
            assert!(!report.contains(&format!("Verdant Stag #{other}")));
            assert_eq!(ab_android_inspection(owner),token);
            assert_eq!(ab_android_inspector(owner,inspected_token([24,25]),output.as_mut_ptr(),output.len()),0);
            assert_eq!(own(owner).unwrap().world.canonical_bytes().unwrap(),exact);
            own(owner).unwrap().selected_creature=Some(u64::MAX);
            let read=ab_android_inspector(owner,token,output.as_mut_ptr(),output.len());
            let gone=std::str::from_utf8(&output[..read]).unwrap();
            assert!(gone.starts_with("Tile 24, 26")&&gone.contains("no longer present"));
            assert!(!gone.contains(&format!("Verdant Stag #{other}")));
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn auxiliary_inspection_tracks_native_movers_without_retargeting_or_exporting() {
        use aetherbox::{civilizations::Culture, exotics::Recipe};
        let owner = ab_android_create(4507, 7, false);
        assert!(!owner.is_null());
        unsafe {
            let host = own(owner).unwrap();
            let (id, (x, y)) = host.world.field().unwrap().individuals()
                .next().map(|a| (a.id(), a.tile())).unwrap();
            set_inspection(host, x, y);
            assert_eq!(host.auxiliary_watch, Some(InspectionSubject::Field(id)));
            assert_eq!(host.selected_creature, None);
            let token = inspected_token([x, y]);
            assert_eq!(ab_android_prepare_export(owner, 1), 0);
            assert_eq!(ab_android_prepare_export(owner, 2), 0);

            let host = own(owner).unwrap();
            for _ in 0..8 {
                host.world.advance().unwrap();
                if host.world.field().unwrap().get(id).unwrap().tile() != (x, y) { break; }
            }
            let (dx, dy) = host.world.field().unwrap().get(id).unwrap().tile();
            assert_ne!((dx, dy), (x, y));
            let before = host.world.canonical_bytes().unwrap();
            let mut output = [0; INSPECTION_CAPACITY];
            let n = ab_android_inspector(owner, token, output.as_mut_ptr(), output.len());
            let report = std::str::from_utf8(&output[..n]).unwrap();
            assert!(report.starts_with(&format!("Tile {dx}, {dy}")));
            assert!(report.contains(&format!("Tracking Field specimen #{id}")));
            assert_eq!(ab_android_inspection(owner), token);
            assert_eq!(ab_android_inspector(owner, inspected_token([dx, dy]), output.as_mut_ptr(), output.len()), 0);
            let host = own(owner).unwrap();
            assert_eq!(host.world.canonical_bytes().unwrap(), before);

            let ex = host.world.spawn_exotic(Recipe::AbyssLantern, 3, 19).unwrap();
            set_inspection(host, 3, 19);
            assert_eq!(host.auxiliary_watch, Some(InspectionSubject::Exotic(ex)));
            for _ in 0..12 {
                host.world.advance().unwrap();
                let a = host.world.exotics().unwrap().get(ex).unwrap();
                if (a.x, a.y) != (3, 19) { break; }
            }
            let a = host.world.exotics().unwrap().get(ex).unwrap();
            assert_ne!((a.x, a.y), (3, 19));
            let n = ab_android_inspector(owner, inspected_token([3, 19]), output.as_mut_ptr(), output.len());
            let report = std::str::from_utf8(&output[..n]).unwrap();
            assert!(report.contains(&format!("Tracking Exotic #{ex}")));
            assert!(report.contains(&format!("Abyss Lantern #{ex}")));
            assert!(!report.contains("Bestiary ·"));

            let host = own(owner).unwrap();
            let world = World::new(4507, Preset::BoxWorld, 64).unwrap();
            host.world = world;
            host.world.found(Culture::Dawnfolk, 27, 30).unwrap();
            set_inspection(host, 27, 30);
            assert_eq!(host.auxiliary_watch, None, "overlapping workers stay a tile inspection");
            let mut observed = false;
            for _ in 0..24 {
                let ids: Vec<_> = host.world.civilizations().workers().iter()
                    .filter(|w| w.hp > 0)
                    .filter(|w| host.world.civilizations().workers().iter()
                        .filter(|other| other.hp > 0 && (other.x, other.y) == (w.x, w.y)).count() == 1)
                    .copied().collect();
                let selected: Vec<_> = ids.into_iter().map(|worker| {
                    set_inspection(host, worker.x, worker.y);
                    assert_eq!(host.auxiliary_watch, Some(InspectionSubject::Worker(worker.id)));
                    (worker, host.auxiliary_watch)
                }).collect();
                host.world.advance().unwrap();
                for (worker, watched) in selected {
                    if let Some(now) = host.world.civilizations().workers().iter().find(|w| w.id == worker.id) {
                        if (now.x, now.y) != (worker.x, worker.y) {
                            let report = inspection_subject(&host.world, worker.x, worker.y, watched).unwrap();
                            assert!(report.starts_with(&format!("Tile {}, {}", now.x, now.y)));
                            assert!(report.contains(&format!("Tracking Worker #{}", worker.id)));
                            assert!(report.contains("Actual job:"));
                            // Force the missing typed key, not a synthetic death.
                            let gone = inspection_subject(&host.world, now.x, now.y, Some(InspectionSubject::Exotic(worker.id))).unwrap();
                            assert!(gone.contains("no longer present"));
                            assert!(!gone.contains("Actual job:"), "same numeric worker ID is not an exotic");
                            observed = true;
                            break;
                        }
                    }
                }
                if observed { break; }
            }
            assert!(observed, "a genuine isolated worker moves in the fixture");
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn android_port_inspector_reports_actual_neighbor_preflight_without_spending() {
        use aetherbox::civilizations::Culture;
        let mut world=World::new(4507,aetherbox::Preset::BoxWorld,32).unwrap();
        let coordinates=|| (0..32).flat_map(|y|(0..32).map(move|x|(x,y)));
        let source=coordinates().find(|&(x,y)|world.found(Culture::Dawnfolk,x,y).is_some()).unwrap();
        coordinates().find(|&(x,y)|world.found(Culture::Dawnfolk,x,y).is_some()).unwrap();
        let before=world.canonical_bytes().unwrap();
        let text=inspection(&world,source.0,source.1).unwrap();
        assert!(text.contains("Voyage check to nearest town #2"));
        assert!(text.contains("Migration: need 2 more wood and 0 more food in reserve"));
        let raid=world.voyage_preview(1,2,aetherbox::civilizations::VoyagePurpose::Raid);
        assert!(text.contains(&format!("Raid: {}",raid.blocker.unwrap().label())));
        assert_eq!(world.canonical_bytes().unwrap(),before);
    }

    #[test]
    fn worker_inspector_reports_real_cortex_intent_and_typed_hazard_memory() {
        use aetherbox::civilizations::{Civilizations, Culture};
        let mut world=World::new(4507,Preset::Continents,32).unwrap();
        let (tx,ty)=(1..31u16).flat_map(|y|(1..31u16).map(move|x|(x,y)))
            .find(|&(x,y)|world.found(Culture::Dawnfolk,x,y).is_some()).unwrap();
        let meadow=world.cell(tx,ty).unwrap();
        let mut civ=Civilizations::new(241,32);
        civ.found(Culture::Dawnfolk,20,20,|_,_|Some(meadow)).unwrap();
        civ.step(1,|x,y| {
            let mut cell=meadow;
            if (x,y)==(21,20){cell.water_mu=600;}
            Some(cell)
        });
        let worker=civ.workers().first().unwrap();
        let brain=civ.neural_snapshot(worker.id).unwrap();
        let intent=brain.proposed_action.and_then(proposed_job).unwrap();
        let mut report=String::new();
        append_worker(&mut report, &civ, worker, false);
        assert!(report.contains(&format!("CORTEX proposed intent: {intent:?}")));
        assert!(report.contains("Latest remembered incident: flood at 21, 20 (tick 1)"));
    }

    #[test]
    fn android_map_export_decodes_real_pixels_and_leaves_live_owner_unchanged() {
        use aetherbox::{studio::StudioFrame, Tool};
        use eidolith_ethelia::png_fast::decode_rgba_png;

        let seed = 71;
        let baseline = Journal::new(seed, Preset::BoxWorld, 32).unwrap().encode();
        let owner = unsafe { ab_android_reopen(baseline.as_ptr(), baseline.len()) };
        assert!(!owner.is_null());
        unsafe {
            let state = |handle| {
                let n = ab_android_save(handle, ptr::null_mut(), 0);
                assert!(n > 0);
                let mut journal = vec![0; n];
                assert_eq!(ab_android_save(handle, journal.as_mut_ptr(), n), n);
                (journal, own(handle).unwrap().world.canonical_bytes().unwrap())
            };
            let export = |handle| {
                let n = ab_android_prepare_export(handle, 0);
                assert!((8..=snapshots::MAX_PNG_BYTES).contains(&n));
                let mut png = vec![0; n];
                assert_eq!(ab_android_take_export(handle, png.as_mut_ptr(), n), n);
                assert_eq!(ab_android_take_export(handle, png.as_mut_ptr(), n), 0);
                let decoded = decode_rgba_png(&png).expect("independent ETHELIA PNG decoder");
                assert_eq!((decoded.width, decoded.height), (512, 512));
                assert!(decoded.data.chunks_exact(4).all(|p| p[3] == 255));
                decoded
            };

            let before = state(owner);
            let first = export(owner);
            assert_eq!(state(owner), before);
            let host = own(owner).unwrap();
            let (x, y) = (16, 16);
            assert_eq!(host.journal.commit(&mut host.world, Command::Terrain {
                x, y, tool: Tool::Lava,
            }).unwrap(), Receipt::Terrain);
            let lava = host.world.cell(x, y).unwrap();
            assert!(lava.lava_mu > 0 && !lava.burning);
            let [sx, sy, tw, th] = host.atlas.rect(StudioFrame::terrain(&lava));
            let source = host.atlas.image.get(sx + tw / 2, sy + th / 2);
            let expected = [source[0], source[1], source[2], 255];
            let after_edit = state(owner);
            assert_ne!(after_edit, before);

            let final_png = export(owner);
            assert_eq!(final_png.get(264, 264), expected);
            assert_ne!(final_png.get(264, 264), first.get(264, 264));
            assert_eq!(final_png.get(8, 8), first.get(8, 8));
            assert_eq!(export(owner).data, final_png.data);
            assert_eq!(state(owner), after_edit);
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn android_live_inspector_exports_distinct_transparent_individual_portraits() {
        use aetherbox::bestiary::Kind;
        use eidolith_ethelia::png_fast::decode_rgba_png;

        let baseline = Journal::new(13, Preset::BoxWorld, 32).unwrap().encode();
        let owner = unsafe { ab_android_reopen(baseline.as_ptr(), baseline.len()) };
        assert!(!owner.is_null());
        unsafe {
            let save_state = |handle| {
                let n = ab_android_save(handle, ptr::null_mut(), 0);
                let mut save = vec![0; n];
                assert!(n > 0);
                assert_eq!(ab_android_save(handle, save.as_mut_ptr(), n), n);
                (save, own(handle).unwrap().world.canonical_bytes().unwrap())
            };
            let host = own(owner).unwrap();
            let mut specimens = Vec::new();
            // Keep the tap fixtures away from both HUD bands.
            'world: for y in 7..23 {
                for x in 6..26 {
                    if let Ok(Receipt::Spawn(id)) = host.journal.commit(
                        &mut host.world, Command::Spawn { kind: Kind::AetherDrift, x, y },
                    ) {
                        specimens.push((id, x, y));
                        if specimens.len() == 2 {
                            break 'world;
                        }
                    }
                }
            }
            assert_eq!(specimens.len(), 2);
            let before = save_state(owner);
            let mut pixels = Vec::new();
            for (id, x, y) in specimens {
                assert_eq!(
                    ab_android_action(owner, 512, 512, 3,
                        (f32::from(x) + 0.5) * 16.0, (f32::from(y) + 0.5) * 16.0, 1.0), 5,
                );
                assert_eq!(ab_android_inspection(owner), inspected_token([x, y]));
                assert_eq!(own(owner).unwrap().selected_creature, Some(id));

                let n = ab_android_prepare_export(owner, 1);
                assert!((8..=snapshots::MAX_PNG_BYTES).contains(&n));
                let mut png = vec![0; n];
                assert_eq!(ab_android_take_export(owner, png.as_mut_ptr(), n), n);
                assert_eq!(ab_android_take_export(owner, png.as_mut_ptr(), n), 0);
                let image = decode_rgba_png(&png).expect("pinned ETHELIA PNG decoder");
                assert_eq!((image.width, image.height), (128, 128));
                for i in 0..128 {
                    assert_eq!(image.get(i, 0), [0; 4]);
                    assert_eq!(image.get(i, 127), [0; 4]);
                    assert_eq!(image.get(0, i), [0; 4]);
                    assert_eq!(image.get(127, i), [0; 4]);
                }
                assert!(image.data.chunks_exact(4).any(|p| p[3] == 255));
                pixels.push(image.data);
                assert_eq!(save_state(owner), before);
            }
            assert_ne!(pixels[0], pixels[1], "same species, different live genomes");
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn exports_and_imports_are_bounded_typed_and_replayable() {
        use aetherbox::bestiary::Kind;
        let source=ab_android_create(4507,0,false);
        let destination=ab_android_create(4508,0,false);
        assert!(!source.is_null()&&!destination.is_null());
        unsafe {
            assert_eq!(ab_android_prepare_export(source,1),0);
            let n=ab_android_prepare_export(source,0);
            assert!((8..=snapshots::MAX_PNG_BYTES).contains(&n));
            let mut png=vec![0;n];
            assert_eq!(ab_android_take_export(source,png.as_mut_ptr(),n),n);
            assert_eq!(&png[..8],b"\x89PNG\r\n\x1a\n");
            assert_eq!(ab_android_take_export(source,png.as_mut_ptr(),n),0);
            let w=own(source).unwrap();
            let (kind,x,y) = (0..w.world.side()).flat_map(|y|(0..w.world.side()).map(move |x|(x,y)))
                .find_map(|(x,y)| {
                     let cell=w.world.cell(x,y)?;
                     let target=own(destination)?.world.cell(x,y)?;
                     Kind::ALL.into_iter().find(|kind|kind.suitable(cell)&&kind.suitable(target)).map(|kind|(kind,x,y))
                }).unwrap();
            let receipt=w.journal.commit(&mut w.world,Command::Spawn{kind,x,y}).unwrap();
            assert!(matches!(receipt,Receipt::Spawn(_)));
            set_inspection(w,x,y);
            let n=ab_android_prepare_export(source,1);
            assert!((8..=snapshots::MAX_PNG_BYTES).contains(&n));
            let mut portrait=vec![0;n];
            assert_eq!(ab_android_take_export(source,portrait.as_mut_ptr(),n),n);
            assert_eq!(&portrait[..8],b"\x89PNG\r\n\x1a\n");
            assert_eq!(ab_android_prepare_export(source,2),CARD_BYTES);
            let mut card=[0;CARD_BYTES];
            assert_eq!(ab_android_take_export(source,card.as_mut_ptr(),card.len()),CARD_BYTES);
            assert_eq!(&card[..4],b"ETH1");
            let target=own(destination).unwrap();
            set_inspection(target,x,y);
            let token=ab_android_inspection(destination);
            assert!(!ab_android_import_eth1(destination,token+1,card.as_ptr(),card.len()));
            assert!(!ab_android_import_eth1(destination,token,card.as_ptr(),card.len()-1));
            let mut corrupted=card;
            corrupted[0]^=1;
            assert!(!ab_android_import_eth1(destination,token,corrupted.as_ptr(),corrupted.len()));
            assert_eq!(own(destination).unwrap().world.bestiary().individuals().len(),0);
            assert!(ab_android_import_eth1(destination,token,card.as_ptr(),card.len()));
            assert!(!ab_android_import_eth1(destination,token,card.as_ptr(),card.len()));
            let n=ab_android_save(destination,ptr::null_mut(),0);
            let mut save=vec![0;n];
            assert_eq!(ab_android_save(destination,save.as_mut_ptr(),n),n);
            assert_eq!(&save[..4],b"ABJ2");
            let reopen=ab_android_reopen(save.as_ptr(),save.len());
            assert!(!reopen.is_null());
            let mut check=vec![0;n];
            assert_eq!(ab_android_save(reopen,check.as_mut_ptr(),n),n);
            assert_eq!(save,check);
            ab_android_destroy(source);
            ab_android_destroy(destination);
            ab_android_destroy(reopen);
        }
    }

    #[test]
    fn native_parented_eth1_v2_keeps_lineage_across_android_local_id_collision() {
        use aetherbox::{bestiary::Kind, civilizations::Culture};

        let source = ab_android_create(9181, 0, false);
        let target = ab_android_create(9182, 0, false);
        assert!(!source.is_null() && !target.is_null());
        let kind = Kind::AetherDrift;
        let mut portable = [0; CARD_BYTES];
        unsafe {
            // The same established Continents64 nursery used by the native
            // hatchling rendering proof. Both actors and child are ABJ actions.
            let host = own(source).unwrap();
            let mut spawn = |x,y| {
                let Receipt::Spawn(id) = host.journal.commit(
                    &mut host.world, Command::Spawn { x, y, kind }
                ).unwrap() else { panic!("native parent"); };
                id
            };
            let (a,b) = (spawn(22,22),spawn(23,22));
            let Receipt::Breed(child) = host.journal.commit(
                &mut host.world, Command::Breed { x:22,y:23,parent_a:a,parent_b:b }
            ).unwrap() else { panic!("native hatchling"); };
            let genome = |id| &host.world.bestiary().get(id).unwrap().organism().blueprint.genome;
            let lineage = genome(child).lineage_id;
            let stage = |id| host.world.bestiary().get(id).unwrap().organism().blueprint.stage;
            let child_stage = stage(child);
            assert_ne!(child_stage, stage(a));
            assert_ne!(child_stage, stage(b));
            let parents = [Some(genome(a).lineage_id), Some(genome(b).lineage_id)];
            assert_ne!(parents[0], parents[1]);
            assert_eq!([genome(child).parent_a,genome(child).parent_b],parents);
            set_inspection(host,22,23);
            assert_eq!(host.selected_creature,Some(child));
            assert_eq!(ab_android_prepare_export(source,2),CARD_BYTES);
            assert_eq!(ab_android_take_export(source,portable.as_mut_ptr(),CARD_BYTES),CARD_BYTES);
            assert_eq!(&portable[..6],b"ETH1\x02\x00");
            let card = TraitCard::import_eth1(&portable).unwrap();
            let blueprint = card.blueprint();
            assert_eq!(blueprint.stage,child_stage);
            assert_eq!(blueprint.key.world_seed,9181);
            assert_eq!(blueprint.key.individual_ordinal,child);
            assert_eq!(blueprint.genome.lineage_id,lineage);
            assert_eq!([blueprint.genome.parent_a,blueprint.genome.parent_b],parents);
            assert_eq!(blueprint.genome.generation,1);
            let optimum = (card.express().thermal_optimum_c * 10.0).round() as i32;

            let host = own(target).unwrap();
            let side = host.world.side();
            let cells = || (1..side-1).flat_map(move |y|(1..side-1).map(move |x|(x,y)));
            // Keep real civic state in the receiving realm to demonstrate that
            // card import does not add, remove, or rewrite civic/social state.
            cells().find(|&(x,y)| host.journal.commit(
                &mut host.world, Command::Found { x,y,culture:Culture::Dawnfolk }
            ).is_ok()).expect("local town");
            let mut tiles = cells().filter(|&(x,y)| (x,y)!=(22,23) &&
                host.world.cell(x,y).is_some_and(|c| kind.suitable(c) &&
                    i32::from(c.temp_d10).abs_diff(optimum) < 230)).take(4).collect::<Vec<_>>();
            assert_eq!(tiles.len(),4);
            let (nursery_x,nursery_y) = tiles.pop().unwrap();
            for (x,y) in tiles {
                assert!(matches!(host.journal.commit(
                    &mut host.world,Command::Spawn { x,y,kind }
                ).unwrap(),Receipt::Spawn(_)));
            }
            let local = host.world.bestiary().get(child).unwrap();
            assert_ne!(local.organism().blueprint.genome.lineage_id,lineage);
            let prior:Vec<_> = host.world.bestiary().individuals().cloned().collect();
            let civic = host.world.civilizations().state_hash();
            assert_eq!(host.world.civilizations().towns().len(),1);
            set_inspection(host,nursery_x,nursery_y);
            assert_eq!(host.selected_creature,None);
            let token=ab_android_inspection(target);
            assert!(ab_android_import_eth1(target,token,portable.as_ptr(),CARD_BYTES));

            let host=own(target).unwrap();
            let imported=host.selected_creature.unwrap();
            assert_ne!(imported,child);
            assert_eq!(host.world.bestiary().individuals().len(),prior.len()+1);
            assert_eq!(host.world.civilizations().state_hash(),civic);
            for existing in &prior {
                assert_eq!(host.world.bestiary().get(existing.id),Some(existing));
            }
            let actor=host.world.bestiary().get(imported).unwrap();
            assert_eq!((actor.x,actor.y),(nursery_x,nursery_y));
            assert_eq!(&actor.organism().blueprint,blueprint);
            assert!(!host.world.bestiary().individuals().any(|a|
                parents.contains(&Some(a.organism().blueprint.genome.lineage_id))));
            let expected_state=host.world.canonical_bytes().unwrap();
            let reexport = |owner| {
                let mut bytes=[0; CARD_BYTES];
                assert_eq!(ab_android_prepare_export(owner,2),CARD_BYTES);
                assert_eq!(ab_android_take_export(owner,bytes.as_mut_ptr(),CARD_BYTES),CARD_BYTES);
                bytes
            };
            // The card contains the blueprint at its current stage, not
            // local coordinates, IDs, state-machine timers, or live vitals.
            // No ticks or edits intervene in this exact-byte comparison.
            assert_eq!(reexport(target),portable);
            assert!(!ab_android_import_eth1(target,token,portable.as_ptr(),CARD_BYTES));

            let n=ab_android_save(target,ptr::null_mut(),0);
            let mut bytes=vec![0;n];
            assert_eq!(ab_android_save(target,bytes.as_mut_ptr(),n),n);
            assert_eq!(&bytes[..4],b"ABJ2");
            let reopened=ab_android_reopen(bytes.as_ptr(),n);
            assert!(!reopened.is_null());
            let cold=own(reopened).unwrap();
            assert_eq!(cold.world.canonical_bytes().unwrap(),expected_state);
            assert_eq!(cold.world.civilizations().state_hash(),civic);
            set_inspection(cold,nursery_x,nursery_y);
            assert_eq!(cold.selected_creature,Some(imported));
            assert_eq!(reexport(reopened),portable);

            ab_android_destroy(source);
            ab_android_destroy(target);
            ab_android_destroy(reopened);
        }
    }

    #[test]
    fn rehearsal_is_exact_and_does_not_touch_the_running_world() {
        let owner = ab_android_create(3505, 1, false);
        assert!(!owner.is_null());
        unsafe {
            let mut before = vec![0; ab_android_save(owner, ptr::null_mut(), 0)];
            assert_eq!(ab_android_save(owner, before.as_mut_ptr(), before.len()), before.len());
            let mut report = [0; 4];
            assert!(!ab_android_rehearse(report.as_mut_ptr(), 3));
            assert!(ab_android_rehearse(report.as_mut_ptr(), 4));
            assert_eq!(report, [6, 3, 1, 3]);
            let mut after = vec![0; before.len()];
            assert_eq!(ab_android_save(owner, after.as_mut_ptr(), after.len()), after.len());
            assert_eq!(before, after);
            assert_eq!(ab_android_tick(owner), 0);
            ab_android_destroy(owner);
        }
    }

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
    #[ignore = "requires genuine pre-siege export from living_civilizations_m3"]
    fn real_siege_cue_abi_plays_once_mutes_and_cold_reopens_silently() {
        let path = std::env::var_os("AETHERBOX_EXPORT_M3_PRE_SIEGE_SAVE")
            .expect("run the mandatory Three Hearths siege producer first");
        let bytes = std::fs::read(path).unwrap();
        let siege = Command::NavalSiege {
            origin: aetherbox::three_hearths::VERDANT_TOWN,
            destination: aetherbox::three_hearths::EMBERBORN_TOWN,
        };
        let mut pcm = vec![0.; CUE_SAMPLES];
        unsafe {
            let fresh = || {
                let host = ab_android_reopen(bytes.as_ptr(), bytes.len());
                assert!(!host.is_null());
                host
            };
            let cue = |host, out: &mut [f32]| ab_android_cue(host, out.as_mut_ptr(), out.len());
            let a = fresh();
            assert_eq!(cue(a, &mut pcm), 0);
            let host = own(a).unwrap();
            assert!(host.journal.commit(&mut host.world, siege).is_ok());
            let saved = host.journal.encode();
            assert_eq!(cue(a, &mut pcm), CUE_SAMPLES);
            assert!(pcm.iter().any(|sample| sample.abs() > 0.002));
            assert!(pcm.chunks_exact(2).any(|lr| lr[0] != lr[1]));
            assert_eq!(cue(a, &mut pcm), 0);
            let host = own(a).unwrap();
            assert!(host.journal.commit(
                &mut host.world,
                Command::NavalSiege {
                    origin: aetherbox::three_hearths::VERDANT_TOWN,
                    destination: aetherbox::three_hearths::VERDANT_TOWN,
                },
            ).is_err());
            assert_eq!(cue(a, &mut pcm), 0);

            let muted = fresh();
            let host = own(muted).unwrap();
            assert!(host.journal.commit(&mut host.world, siege).is_ok());
            assert_eq!(ab_android_cue(muted, ptr::null_mut(), 0), 0);
            assert_eq!(cue(muted, &mut pcm), 0);
            let cold = ab_android_reopen(saved.as_ptr(), saved.len());
            assert!(!cold.is_null());
            assert_eq!(cue(cold, &mut pcm), 0);
            for handle in [a, muted, cold] {
                ab_android_destroy(handle);
            }
        }
    }

    #[test]
    fn real_siltweave_sounds_once_without_replay_or_failed_cast_noise() {
        use aetherbox::{
            powers::Intensity,
            siltweave::{SiltweaveReceipt, SiltweaveSpec},
            soundscape::EventKind,
            Tool,
        };
        let mut journal = Journal::new(4507, Preset::BoxWorld, 32).unwrap();
        let mut world = World::new(4507, Preset::BoxWorld, 32).unwrap();
        for tool in [Tool::Raise, Tool::Rain] {
            journal.commit(&mut world, Command::Terrain { x: 2, y: 21, tool }).unwrap();
        }
        journal.advance(&mut world).unwrap();
        let before = journal.encode();
        world.take_sound_events();
        let command = Command::Siltweave(SiltweaveSpec {
            x: 3, y: 21, radius: 0, intensity: Intensity::Grand,
        });
        let receipt = Receipt::SiltweaveSettled(SiltweaveReceipt {
            settled_mu: 2, source_tiles: 1, bank_tiles: 1,
        });
        assert_eq!(journal.commit(&mut world, command).unwrap(), receipt);
        let events = world.take_sound_events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, EventKind::SiltSettled);
        let expected = soundscape::synthesize(4507, &events, &[], CUE_MS);
        let mut rain = events[0];
        rain.kind = EventKind::Water;
        assert_ne!(expected, soundscape::synthesize(4507, &[rain], &[], CUE_MS));

        let mut pcm = vec![0.; CUE_SAMPLES];
        unsafe {
            let owner = ab_android_reopen(before.as_ptr(), before.len());
            assert!(!owner.is_null());
            let cue = |host, out: &mut [f32]| ab_android_cue(host, out.as_mut_ptr(), out.len());
            assert_eq!(cue(owner, &mut pcm), 0); // No old Rain or Raise after reopening.
            let host = own(owner).unwrap();
            assert_eq!(host.journal.commit(&mut host.world, command).unwrap(), receipt);
            let encoded = host.journal.encode();
            assert_eq!(encoded, journal.encode());
            assert_eq!(cue(owner, &mut pcm), CUE_SAMPLES);
            assert_eq!(pcm, expected);
            assert!(pcm.iter().any(|s| s.abs() > 0.0001));
            assert!(pcm.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
            assert_eq!(cue(owner, &mut pcm), 0);
            let host = own(owner).unwrap();
            assert!(host.journal.commit(&mut host.world, command).is_err());
            assert_eq!(cue(owner, &mut pcm), 0);
            let restored = ab_android_reopen(encoded.as_ptr(), encoded.len());
            assert!(!restored.is_null());
            assert_eq!(cue(restored, &mut pcm), 0);
            ab_android_destroy(restored);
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

    /// Real seed-7 fixture: only public journal commands; the staging paint
    /// rolls give two living towns resources and scarcity, then native war.
    fn native_paid_wardglint_fixture() -> (Vec<u8>, Vec<u8>, Vec<u8>) {
        use aetherbox::{biome_brush::{transform, Profile}, civilizations::{Culture, Relation}, wardglint::{Outcome, Request}, Tool};
        let mut world = World::new(7, Preset::BoxWorld, 32).unwrap();
        let mut log = Journal::new(7, Preset::BoxWorld, 32).unwrap();
        let (x,y) = (8..20).flat_map(|y| (8..18).map(move |x| (x,y))).find(|&(x,y)| {
            (x..=x+6).all(|nx| world.cell(nx,y).is_some_and(|c| {
                c.material.is_solid() && c.water_mu==0 && c.lava_mu==0
                    && c.ice_mu==0 && !c.burning && c.temp_d10<420
            }))
        }).expect("known open terrain");
        let original = world.cell(x,y).unwrap();
        // Use the public biome palette solely to obtain canonical material
        // identifiers, not to modify or initialize any live cells.
        let [stone,timber,sand] = [Profile::ShaleStep, Profile::CanopyHollow, Profile::Sunbarrow]
            .map(|p| transform(p,original).unwrap().after.material);
        for (id,dx,culture) in [(1,0,Culture::Stonekin),(2,6,Culture::Emberborn)] {
            assert_eq!(log.commit(&mut world,Command::Found{x:x+dx,y,culture}).unwrap(),Receipt::Found(id));
        }
        let mut fort = None;
        for tick in 0..=64 {
            if fort.is_none() && log.commit(&mut world,Command::Fortify(1)).is_ok() {fort=Some(tick);}
            let civ=world.civilizations();
            let mut soil=std::collections::BTreeMap::new();
            for worker in civ.workers() {
                let town=civ.towns()[(worker.town-1) as usize];
                let cell=world.cell(worker.x,worker.y).unwrap();
                let material=if worker.town!=1 {sand}
                    else if town.food>=u16::from(town.residents)*6+8 && town.stone<170 && tick%6!=0 && cell.durability>=20 {stone}
                    else {timber};
                soil.entry((worker.x,worker.y)).or_insert(material);
            }
            for ((x,y),material) in soil {
                let c=world.cell(x,y).unwrap();
                if c.material!=material || (material==timber&&c.vegetation_mu<25) {
                    log.commit(&mut world,Command::Terrain{x,y,tool:Tool::Paint(material)}).unwrap();
                }
            }
            log.advance(&mut world).unwrap();
        }
        assert_eq!(fort,Some(64));
        assert_eq!(world.civilizations().relation(1,2),Some(Relation::War));
        let old=log.encode();
        assert_eq!(&old[..4],b"ABJ1");
        let paid=world.civilizations().towns()[0].wood;
        assert_eq!(paid,3);
        let Receipt::Wardglint(r)=log.commit(&mut world,Command::Wardglint(Request{
            town:1,defender:8,hostile:4,
        })).unwrap() else {panic!("missing native Wardglint receipt")};
        assert_eq!(r.outcome,Outcome::Hit{victim:4,amount:8});
        assert_eq!(world.civilizations().towns()[0].wood,paid-1);
        let bytes=log.encode();
        assert_eq!(&bytes[..4],b"ABJ3");
        assert_eq!(&bytes[28..old.len()-4],&old[28..old.len()-4]);
        (old,bytes,world.canonical_bytes().unwrap())
    }

    #[test]
    fn wardglint_abj3_real_positive_ffi_reopens_saves_and_never_uses_private_cache() {
        let (before, abj3, canonical)=native_paid_wardglint_fixture();
        unsafe {
            let owner=ab_android_reopen(before.as_ptr(),before.len());
            assert!(!owner.is_null());
            let staged=ab_android_reopen(abj3.as_ptr(),abj3.len());
            assert!(!staged.is_null());
            let save=|host| {
                let size=ab_android_save(host,ptr::null_mut(),0);
                let mut result=vec![0;size];
                assert_eq!(ab_android_save(host,result.as_mut_ptr(),size),size);
                result
            };
            let owner_canonical=own(owner).unwrap().world.canonical_bytes().unwrap();
            assert_eq!(save(staged),abj3);
            assert_eq!(own(staged).unwrap().world.canonical_bytes().unwrap(),canonical);
            assert_eq!(ab_android_prepare_checkpoint(staged),0);
            // A valid cache from a real legacy owner, not arbitrary foreign
            // host bytes. ABJ3 must never populate the local candidate lane.
            let control=ab_android_create(7,3,false);
            assert!(!control.is_null());
            let length=ab_android_prepare_checkpoint(control);
            assert!(length>=12);
            let mut cache=vec![0;length];
            assert_eq!(ab_android_take_checkpoint(control,cache.as_mut_ptr(),length),length);
            let control_save=save(control);
            let legacy_cache=ab_android_reopen_local(control_save.as_ptr(),control_save.len(),cache.as_ptr(),length);
            assert!(!legacy_cache.is_null());
            ab_android_destroy(legacy_cache);
            assert!(ab_android_reopen_local(abj3.as_ptr(),abj3.len(),cache.as_ptr(),length).is_null());
            let mut corrupt=abj3.clone();
            let end=corrupt.len()-1;
            corrupt[end]^=1;
            let mut newer=abj3.clone();
            newer[3]=b'4';
            for invalid in [&corrupt[..], &newer[..], &abj3[..abj3.len()-1]] {
                assert!(ab_android_reopen(invalid.as_ptr(),invalid.len()).is_null());
                assert_eq!(save(owner),before);
                assert_eq!(save(staged),abj3);
                assert_eq!(own(owner).unwrap().world.canonical_bytes().unwrap(),owner_canonical);
                assert_eq!(own(staged).unwrap().world.canonical_bytes().unwrap(),canonical);
            }
            ab_android_destroy(control);
            ab_android_destroy(staged);
            ab_android_destroy(owner);
        }
    }

    #[test]
    fn farmhand_abj4_reopens_paid_crop_through_ffi_and_refuses_private_cache() {
        use aetherbox::{civilizations::Culture, crop_plots::CropEvent};
        let mut journal = Journal::new(4507, Preset::BoxWorld, 32).unwrap();
        let mut world = World::new(4507, Preset::BoxWorld, 32).unwrap();
        let (x, y) = (8..24)
            .flat_map(|y| (8..24).map(move |x| (x, y)))
            .find(|&(x, y)| {
                [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]
                    .into_iter()
                    .all(|(x, y)| world.cell(x, y).is_some_and(|c| {
                        // Native Soil is both erodible and flammable.
                        c.material.is_erodible()
                            && c.material.is_flammable()
                            && c.water_mu == 0
                            && c.soil_moisture_mu >= 260
                            && (120..=320).contains(&c.temp_d10)
                    }))
            })
            .expect("known crop meadow");
        assert_eq!(
            journal.commit(&mut world, Command::Found { x, y, culture: Culture::Dawnfolk }).unwrap(),
            Receipt::Found(1)
        );
        let Receipt::CropPlanted(plot) = journal.commit(
            &mut world, Command::PlantCrop { town: 1, x: x + 1, y: y + 1 }
        ).unwrap() else { panic!("paid crop absent"); };
        assert_eq!(world.civilizations().towns()[0].food, 16);
        let legacy = journal.encode();
        let Receipt::FarmhandAssigned { town, order } =
            journal.commit(&mut world, Command::AssignFarmhand(plot)).unwrap()
        else { panic!("live farmhand absent"); };
        assert_eq!(town, 1);
        assert_eq!(order.plot, plot);
        let abj4 = journal.encode();
        assert_eq!(&legacy[..4], b"ABJ1");
        assert_eq!(&abj4[..4], b"ABJ4");

        unsafe {
            let candidate = ab_android_reopen(abj4.as_ptr(), abj4.len());
            let control = ab_android_reopen(legacy.as_ptr(), legacy.len());
            assert!(!candidate.is_null() && !control.is_null());
            let save = |host| {
                let n = ab_android_save(host, ptr::null_mut(), 0);
                assert!(n > 0);
                let mut bytes = vec![0; n];
                assert_eq!(ab_android_save(host, bytes.as_mut_ptr(), n), n);
                bytes
            };
            let canonical = |host| own(host).unwrap().world.canonical_bytes().unwrap();
            assert_eq!(save(candidate), abj4);
            assert_eq!(canonical(candidate), world.canonical_bytes().unwrap());
            assert_eq!(own(candidate).unwrap().world.farmhand(1), Some(order));
            let legacy_state = canonical(control);
            let n = ab_android_prepare_checkpoint(control);
            assert!(n > 0);
            let mut cache = vec![0; n];
            assert_eq!(ab_android_take_checkpoint(control, cache.as_mut_ptr(), n), n);
            let legacy_cached = ab_android_reopen_local(legacy.as_ptr(), legacy.len(), cache.as_ptr(), n);
            assert!(!legacy_cached.is_null());
            ab_android_destroy(legacy_cached);
            assert_eq!(ab_android_prepare_checkpoint(candidate), 0);
            assert!(ab_android_reopen_local(abj4.as_ptr(), abj4.len(), cache.as_ptr(), n).is_null());

            let mut corrupt = abj4.clone();
            *corrupt.last_mut().unwrap() ^= 1;
            let mut unknown = abj4.clone();
            unknown[3] = b'5';
            for invalid in [&corrupt[..], &unknown[..], &abj4[..abj4.len() - 1]] {
                assert!(ab_android_reopen(invalid.as_ptr(), invalid.len()).is_null());
                assert_eq!(save(candidate), abj4);
                assert_eq!(canonical(candidate), world.canonical_bytes().unwrap());
                assert_eq!(save(control), legacy);
                assert_eq!(canonical(control), legacy_state);
            }

            for _ in 0..12 {
                journal.advance(&mut world).unwrap();
                assert_eq!(ab_android_action(candidate, 320, 480, 0, 0., 0., 1.), 1);
                assert_eq!(canonical(candidate), world.canonical_bytes().unwrap());
                if world.crop_receipts().any(|r| r.id == plot && r.event == CropEvent::Harvested) {
                    break;
                }
            }
            assert!(world.crop_receipts().any(|r| r.id == plot && r.event == CropEvent::Harvested));
            assert_eq!(save(candidate), journal.encode());
            ab_android_destroy(candidate);
            ab_android_destroy(control);
        }
    }

    // Mirror the public migrant_journal fixture's authored corridor and
    // bounded natural worker search without adding an engine dependency here.
    fn migrant_ffi_fixture() -> (Journal, World, u32) {
        use aetherbox::{
            biome_brush::{transform, Profile},
            civilizations::{Culture, EventKind},
            Tool,
        };

        const SIDE: u16 = 32;
        const HOME: (u16, u16) = (10, 16);
        const SITE: (u16, u16) = (16, 16);
        const STOCK_DEADLINE: u64 = 72;

        fn edit(j: &mut Journal, w: &mut World, x: u16, y: u16, tool: Tool) {
            assert_eq!(
                j.commit(w, Command::Terrain { x, y, tool }).unwrap(),
                Receipt::Terrain
            );
        }

        fn prepare_corridor(j: &mut Journal, w: &mut World, soil: Tool) {
            // Put the official forestry fixture on a high walkable bench. Changes
            // are ordinary player powers; never assign resident positions or stocks.
            for x in HOME.0..=SITE.0 {
                edit(j, w, x, HOME.1, soil);
                while w.cell(x, HOME.1).unwrap().elevation_cm < 600 {
                    edit(j, w, x, HOME.1, Tool::Raise);
                }
                while w.cell(x, HOME.1).unwrap().elevation_cm >= 720 {
                    edit(j, w, x, HOME.1, Tool::Lower);
                }
            }
        }

        fn renew_worksites(j: &mut Journal, w: &mut World, timber: Tool) {
            for y in 13u16..=19 {
                for x in 7u16..=13 {
                    if x.abs_diff(HOME.0) + y.abs_diff(HOME.1) <= 3 {
                        edit(j, w, x, y, timber);
                    }
                }
            }
        }

        fn at_home_candidate(w: &World) -> Option<u32> {
            let civ = w.civilizations();
            let t = civ.towns().first()?;
            if t.residents < 4 || t.hungry_ticks != 0 || t.food < 32 || t.wood < 4 {
                return None;
            }
            let leader = civ.leader(t.id)?;
            civ.workers()
                .iter()
                .filter(|a| a.town == t.id && a.hp >= 70 && (a.x, a.y) == HOME && a.id != leader.worker_id)
                .map(|a| a.id)
                .min()
        }

        for seed in [2, 3, 4507] {
            let mut w = World::new(seed, Preset::BoxWorld, SIDE).unwrap();
            let mut j = Journal::new(seed, Preset::BoxWorld, SIDE).unwrap();
            // Derive engine material values from the public palette; retain
            // the exact original Journal Paint operations and no live fixture writes.
            let (soil, timber) = (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)))
                .find_map(|(x, y)| {
                    let c = w.cell(x, y)?;
                    let soil = transform(Profile::Hearthmeadow, c).ok()?.after.material;
                    let timber = transform(Profile::CanopyHollow, c).ok()?.after.material;
                    Some((Tool::Paint(soil), Tool::Paint(timber)))
                })
                .expect("public palette material probes");
            prepare_corridor(&mut j, &mut w, soil);
            renew_worksites(&mut j, &mut w, timber);
            if j.commit(
                &mut w,
                Command::Found {
                    culture: Culture::Stonekin,
                    x: HOME.0,
                    y: HOME.1,
                },
            )
            .ok()
                != Some(Receipt::Found(1))
            {
                continue;
            }
            while w.tick() < STOCK_DEADLINE {
                if let Some(worker) = at_home_candidate(&w) {
                    let bench_still_dry = (HOME.0..=SITE.0).all(|x| {
                        w.cell(x, HOME.1).is_some_and(|cell| {
                            cell.water_mu <= 32 && cell.ice_mu == 0 && cell.lava_mu == 0
                        })
                    });
                    if bench_still_dry {
                        assert!(w
                            .civilizations()
                            .events()
                            .any(|e| e.kind == EventKind::Birth));
                        return (j, w, worker);
                    }
                }
                if w.tick() % 2 == 0 {
                    renew_worksites(&mut j, &mut w, timber);
                }
                j.advance(&mut w).unwrap();
            }
        }
        panic!("no eligible born-and-fed town sent a live nonleader to its center");
    }

    #[test]
    fn migrant_abj5_ffi_preserves_named_walk_through_arrival_and_full_replay() {
        let (mut journal, mut world, worker) = migrant_ffi_fixture();
        let legacy = journal.encode();
        let Receipt::MigrantLaunched(_) = journal.commit(
            &mut world, Command::LaunchMigrant { source: 1, worker, x: 16, y: 16 }
        ).unwrap() else { panic!("real travel did not launch"); };
        assert_eq!(world.civilizations().towns().len(), 1);
        let active = journal.encode();
        assert_eq!(&active[..4], b"ABJ5");

        unsafe {
            let incumbent = ab_android_reopen(legacy.as_ptr(), legacy.len());
            let candidate = ab_android_reopen(active.as_ptr(), active.len());
            assert!(!incumbent.is_null() && !candidate.is_null());

            let save = |host| {
                let len = ab_android_save(host, ptr::null_mut(), 0);
                assert!(len > 0);
                let mut bytes = vec![0; len];
                assert_eq!(ab_android_save(host, bytes.as_mut_ptr(), len), len);
                bytes
            };
            let state = |host| own(host).unwrap().world.canonical_bytes().unwrap();
            let legacy_state = state(incumbent);
            assert_eq!(save(candidate), active);
            assert_eq!(state(candidate), world.canonical_bytes().unwrap());

            let n = ab_android_prepare_checkpoint(incumbent);
            assert!(n > 0);
            let mut cache = vec![0; n];
            assert_eq!(ab_android_take_checkpoint(incumbent, cache.as_mut_ptr(), n), n);
            let cached = ab_android_reopen_local(legacy.as_ptr(), legacy.len(), cache.as_ptr(), n);
            assert!(!cached.is_null());
            assert_eq!(state(cached), legacy_state);
            ab_android_destroy(cached);
            assert_eq!(ab_android_prepare_checkpoint(candidate), 0);
            assert!(ab_android_reopen_local(active.as_ptr(), active.len(), cache.as_ptr(), n).is_null());

            let mut corrupt = active.clone();
            *corrupt.last_mut().unwrap() ^= 1;
            let mut downgraded = active.clone();
            downgraded[3] = b'4';
            // Repair the outer checksum so canonical feature-version validation,
            // not merely checksum rejection, must fail.
            let end = downgraded.len() - 4;
            let mut crc = u32::MAX;
            for byte in &downgraded[..end] {
                crc ^= u32::from(*byte);
                for _ in 0..8 {
                    let polynomial = if crc & 1 != 0 { 0xedb8_8320 } else { 0 };
                    crc = (crc >> 1) ^ polynomial;
                }
            }
            downgraded[end..].copy_from_slice(&(!crc).to_le_bytes());
            for invalid in [&corrupt[..], &downgraded[..], &active[..active.len() - 1]] {
                assert!(ab_android_reopen(invalid.as_ptr(), invalid.len()).is_null());
                assert_eq!(save(incumbent), legacy);
                assert_eq!(state(incumbent), legacy_state);
                assert_eq!(save(candidate), active);
                assert_eq!(state(candidate), world.canonical_bytes().unwrap());
            }

            let mut prior = (10u16, 16u16);
            let mut moves = 0;
            for _ in 0..20 {
                journal.advance(&mut world).unwrap();
                assert_eq!(ab_android_action(candidate, 320, 480, 0, 0., 0., 1.), 1);
                assert_eq!(state(candidate), world.canonical_bytes().unwrap());
                let civ = own(candidate).unwrap().world.civilizations();
                let named = civ.workers().iter().find(|w| w.id == worker).unwrap();
                let tile = (named.x, named.y);
                let distance = prior.0.abs_diff(tile.0) + prior.1.abs_diff(tile.1);
                assert!(distance <= 1);
                moves += distance;
                prior = tile;
                if civ.towns().len() == 2 {
                    let daughter = civ.towns()[1];
                    assert_eq!((daughter.x, daughter.y), (16, 16));
                    assert!(moves >= 6);
                    assert_eq!(named.town, daughter.id);
                    assert_eq!(civ.leader(daughter.id).unwrap().worker_id, worker);
                    break;
                }
                assert_eq!(named.town, 1);
            }
            assert_eq!(own(candidate).unwrap().world.civilizations().towns().len(), 2);
            let terminal = save(candidate);
            assert_eq!(terminal, journal.encode());
            let reopened = ab_android_reopen(terminal.as_ptr(), terminal.len());
            assert!(!reopened.is_null());
            assert_eq!(save(reopened), terminal);
            assert_eq!(state(reopened), state(candidate));
            ab_android_destroy(reopened);
            ab_android_destroy(candidate);
            ab_android_destroy(incumbent);
        }
    }

    #[test]
    fn three_hearths_selector_and_enriched_town_inspector_match_replay() {
        let host = ab_android_create_sized(7433, 8, false, 64);
        assert!(!host.is_null());
        unsafe {
            assert!(ab_android_create_sized(1, 8, false, 64).is_null());
            assert!(ab_android_create_sized(7433, 8, true, 64).is_null());
            assert!(ab_android_create_sized(7433, 8, false, 32).is_null());
            let inner = own(host).unwrap();
            assert_eq!(inner.world.seed(), 7433);
            assert_eq!(inner.world.side(), 64);
            assert_eq!(inner.world.civilizations().towns().len(), 3);
            assert_eq!(inner.world.calamities().encounters().len(), 1);
            let report = inspection(&inner.world, 20, 32).unwrap();
            assert!(report.contains("Town Verdant #1"));
            assert!(report.contains("Camp") || report.contains("Hamlet"));
            assert!(report.contains("Leader:"));
            assert!(report.contains("Defense:"));
            assert!(report.contains("Siege:"));
            let n = ab_android_save(host, ptr::null_mut(), 0);
            let mut saved = vec![0; n];
            assert_eq!(ab_android_save(host, saved.as_mut_ptr(), n), n);
            let reopened = ab_android_reopen(saved.as_ptr(), n);
            assert!(!reopened.is_null());
            assert_eq!(
                own(reopened).unwrap().world.canonical_bytes().unwrap(),
                own(host).unwrap().world.canonical_bytes().unwrap()
            );
            ab_android_destroy(reopened);
            ab_android_destroy(host);
        }
    }

    #[test]
    fn v010_android_inspector_matches_golden_fixtures() {
        let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/v010");
        let cases = [
            ("harbor_pact_supply", [10u16, 16u16]),
            ("rain_age_tick96", [8u16, 8u16]),
            ("siltweave_two_unit", [3u16, 21u16]),
        ];
        for (name, tile) in cases {
            let dir = base.join(name);
            let saved = std::fs::read(dir.join("journal.abj")).unwrap();
            let host = unsafe { ab_android_reopen(saved.as_ptr(), saved.len()) };
            assert!(!host.is_null(), "failed to reopen {name}");
            unsafe {
                let inner = own(host).unwrap();
                assert_eq!(inner.world.ruleset(), aetherbox::Ruleset::V010);
                let side = inner.world.side();
                let pitch = 640.0 / side as f32;
                let px = (tile[0] as f32 + 0.5) * pitch;
                let py = (tile[1] as f32 + 0.5) * pitch;
                let _ = ab_android_action(host, 640, 640, 3, px, py, 1.0);
                let token = ab_android_inspection(host);
                assert_ne!(token, 0, "{name} did not select tile");
                let mut buf = vec![0u8; INSPECTION_CAPACITY];
                for delta in [0usize, 1, 8] {
                    let steps = match delta {
                        0 => 0,
                        1 => 1,
                        _ => 7,
                    };
                    for _ in 0..steps {
                        assert_eq!(ab_android_action(host, 640, 640, 0, 0.0, 0.0, 1.0), 1);
                    }
                    let n = ab_android_inspector(host, token, buf.as_mut_ptr(), buf.len());
                    assert!(n > 0, "{name} +{delta}: empty inspector");
                    let got = std::str::from_utf8(&buf[..n]).unwrap();
                    let exp =
                        std::fs::read_to_string(dir.join(format!("inspector_{delta}.txt")))
                            .unwrap();
                    assert_eq!(got, exp, "{name} +{delta}: inspector mismatch");
                }
                ab_android_destroy(host);
            }
        }
    }

    #[test]
    fn ruleset_flag_creates_empty_abj8_and_preserves_legacy_v010() {
        let v020 = ab_android_create_sized(4507, RULESET_V020_FLAG, false, 64);
        assert!(!v020.is_null());
        unsafe {
            assert_eq!(own(v020).unwrap().world.ruleset(), aetherbox::Ruleset::V020);
            let n = ab_android_save(v020, ptr::null_mut(), 0);
            let mut bytes = vec![0u8; n];
            assert_eq!(ab_android_save(v020, bytes.as_mut_ptr(), n), n);
            assert_eq!(&bytes[..4], b"ABJ8");
            assert_eq!(bytes[15], 1);
            let reopened = ab_android_reopen(bytes.as_ptr(), n);
            assert!(!reopened.is_null());
            assert_eq!(own(reopened).unwrap().world.ruleset(), aetherbox::Ruleset::V020);
            ab_android_destroy(reopened);
            ab_android_destroy(v020);
        }
        // Starter shortcuts reject the V020 flag; Three Hearths is natively V020.
        assert!(ab_android_create_sized(3, 6 | RULESET_V020_FLAG, false, 32).is_null());
        assert!(ab_android_create_sized(4507, 7 | RULESET_V020_FLAG, false, 64).is_null());
        assert!(ab_android_create_sized(7433, 8 | RULESET_V020_FLAG, false, 64).is_null());
        let th = ab_android_create_sized(7433, 8, false, 64);
        assert!(!th.is_null());
        unsafe {
            assert_eq!(own(th).unwrap().world.ruleset(), aetherbox::Ruleset::V020);
            let n = ab_android_save(th, ptr::null_mut(), 0);
            let mut bytes = vec![0u8; n];
            assert_eq!(ab_android_save(th, bytes.as_mut_ptr(), n), n);
            assert_eq!(&bytes[..4], b"ABJ8");
            assert_eq!(bytes[15], 1);
            ab_android_destroy(th);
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

    #[test]
    fn m4_outcome_export_ui_only_zero_journal_and_eight_slot_eth1_abi() {
        let host = ab_android_create_sized(777, 3, false, 64);
        assert!(!host.is_null());
        unsafe {
            let save = |p: *mut Host| {
                let n = ab_android_save(p, ptr::null_mut(), 0);
                let mut out = vec![0u8; n];
                assert_eq!(ab_android_save(p, out.as_mut_ptr(), n), n);
                out
            };
            let take_outcome = |p: *mut Host| {
                let n = ab_android_prepare_export(p, LAST_OUTCOME_TEXT);
                if n == 0 {
                    return None;
                }
                let mut buf = vec![0u8; n];
                assert_eq!(ab_android_take_export(p, buf.as_mut_ptr(), n), n);
                String::from_utf8(buf).ok()
            };

            // Before any command, no outcome text is staged.
            assert_eq!(take_outcome(host), None);

            // UI-only pause toggle / inspect tap never writes journal entries.
            let initial = save(host);
            assert_eq!(ab_android_action(host, 320, 480, 5, 0., 0., 1.), 1);
            assert_eq!(ab_android_action(host, 320, 480, 3, 160., 160., 1.), 5);
            assert_eq!(save(host), initial);

            // Recording accepted and rejected outcomes surfaces cleanly through kind=6
            // without adding any JNI export.
            own(host).unwrap().ui.record_outcome(true, "Age changed: Frostveil");
            assert_eq!(
                take_outcome(host).as_deref(),
                Some("OK: Age changed: Frostveil")
            );
            own(host)
                .unwrap()
                .ui
                .record_outcome(false, "Magma vent rejected: Bedrock");
            assert_eq!(
                take_outcome(host).as_deref(),
                Some("REJECTED: Magma vent rejected: Bedrock")
            );

            // All 8 TraitSlots edit cleanly and export/import valid 228-byte ETH1,
            // while forged bytes are rejected without mutating the journal.
            let inner = own(host).unwrap();
            let site = (24u16..40)
                .flat_map(|y| (24u16..40).map(move |x| (x, y)))
                .find(|&(x, y)| {
                    inner.world.cell(x, y).is_some_and(|c| {
                        c.material.is_solid() && c.water_mu == 0 && c.lava_mu == 0
                    })
                })
                .unwrap();
            inner
                .journal
                .commit(
                    &mut inner.world,
                    aetherbox::journal::Command::Terrain {
                        x: site.0,
                        y: site.1,
                        tool: aetherbox::Tool::Paint(eidolith::entropy::EntropyMaterial::Soil),
                    },
                )
                .unwrap();
            let id = inner
                .journal
                .commit(
                    &mut inner.world,
                    aetherbox::journal::Command::Spawn {
                        x: site.0,
                        y: site.1,
                        kind: aetherbox::bestiary::Kind::VerdantStag,
                    },
                )
                .unwrap();
            let aetherbox::journal::Receipt::Spawn(actor_id) = id else {
                panic!("expected spawn");
            };
            for slot in aetherbox::trait_book::TraitSlot::ALL {
                inner
                    .journal
                    .commit(
                        &mut inner.world,
                        aetherbox::journal::Command::Trait {
                            id: actor_id,
                            slot: slot as u8,
                            value_permille: if slot == aetherbox::trait_book::TraitSlot::ThermalComfort {
                                500
                            } else {
                                640
                            },
                        },
                    )
                    .unwrap();
            }
            inner.selected_creature = Some(actor_id);
            inner.inspected = Some([site.0, site.1]);
            let card_len = ab_android_prepare_export(host, 2);
            assert_eq!(card_len, CARD_BYTES);
            let mut card = vec![0u8; card_len];
            assert_eq!(ab_android_take_export(host, card.as_mut_ptr(), card_len), card_len);
            let token = inspected_token([site.0, site.1]);
            let before_forged = save(host);
            let mut forged = card.clone();
            forged[card_len - 1] ^= 0xAA;
            assert!(!ab_android_import_eth1(host, token, forged.as_ptr(), card_len));
            assert_eq!(save(host), before_forged);

            ab_android_destroy(host);
        }
    }
}
