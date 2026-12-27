//! Versioned C ABI for EIDOLITH v0.6.0 AION (works across `minimal-headless`,
//! `renderer-only`, and `full-simulation` feature builds).
#![deny(unsafe_op_in_unsafe_fn)]

use eidolith::aegis_governor::{
    AegisBudgetDecision, AegisGovernor, AegisProfile, HostHardwareLimits, HostTelemetryInput,
};
use eidolith::nexus::{
    crc32_ieee, CapabilityFlags, CapabilityRegistry, NexusEngine, NexusError, NexusSettingsV1,
    CAP_ORACLE, EIDOLITH_VERSION_MAJOR, EIDOLITH_VERSION_MINOR, EIDOLITH_VERSION_PATCH,
    NEXUS_MODE_DIAGNOSTICS_ENABLED,
};
#[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
use eidolith::nexus::{fnv1a_mix, CAP_ATLAS, CAP_CHRONOS, NEXUS_MODE_ALLOW_AGGREGATION};
#[cfg(any(feature = "legacy-subsystems", feature = "renderer-only"))]
use eidolith::nexus::CAP_LUMEN_II;
#[cfg(feature = "legacy-subsystems")]
use eidolith::nexus::{CAP_ENTROPY, CAP_GENESIS};
use eidolith::oracle::{
    MetricValue, OracleProfiler, OracleReplaySettings, OracleTickRecord, SubsystemTimingsUs,
    ORACLE_SCHEMA_VERSION,
};
use eidolith::velocity::ThermalState;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Instant;

#[cfg(feature = "legacy-subsystems")]
use eidolith::chronos::{
    ChronosConfig, ChronosEntity, ChronosWorld, InterestPoint,
};
#[cfg(not(feature = "legacy-subsystems"))]
#[allow(unused_imports)]
use eidolith::nexus::CAP_NEXUS;

#[cfg(all(not(feature = "legacy-subsystems"), feature = "minimal-headless"))]
use eidolith::chronos::{ChronosConfig, ChronosEntity, ChronosWorld, InterestPoint};

#[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
use eidolith::atlas::{AtlasRegionKey, AtlasRequestPriority, AtlasStreamer, MemoryAtlasBackend};
#[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
use eidolith::hyperion::{ChunkCoord, EntityId, FidelityTier};

#[cfg(any(feature = "legacy-subsystems", feature = "renderer-only"))]
use eidolith::lumen_aion::{
    AionLight, EnvWeights, LumenAionPipeline, LumenQuadInstance, SpriteSubmission,
};

#[cfg(feature = "legacy-subsystems")]
use eidolith::entropy::{EdgePolicy, EntropyCell, EntropyGeometry, EntropyMaterial, EntropyWorld};
#[cfg(feature = "legacy-subsystems")]
use eidolith::genesis_alife::{
    GenesisAdaptationMode, GenesisConfig, GenesisRuntime, HabitatState, TrophicRole,
};

const EIDOLITH_AION_ABI_VERSION: u32 = 1;
const ERR_OK: i32 = 0;
const ERR_NULL: i32 = -1;
const ERR_BAD_ARG: i32 = -2;
const ERR_BAD_STRUCT_SIZE: i32 = -3;
const ERR_UNSUPPORTED_VER: i32 = -4;
const ERR_MISSING_DEP: i32 = -5;
const ERR_CAP_UNAVAILABLE: i32 = -6;
const ERR_INVALID_COMBO: i32 = -7;
const ERR_BUFFER_TOO_SMALL: i32 = -8;
const ERR_FULL: i32 = -9;
const ERR_CORRUPT: i32 = -10;
const ERR_STATE: i32 = -11;
const ERR_THREAD_AFFINITY: i32 = -12;
const ERR_PANIC: i32 = -13;

const AION_CK_MAGIC: &[u8; 4] = b"AICK";
const AION_CK_VERSION: u16 = 1;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EidolithAionConfigV1 {
    pub abi_version: u32,
    pub struct_size: u32,
    pub world_seed: u64,
    pub world_width: i32,
    pub world_height: i32,
    pub requested_capabilities: u32,
    pub mode_flags: u32,
    pub worker_count: u32,
    pub aegis_profile: u32,
    pub max_memory_bytes: u64,
    pub max_agents: u32,
    pub max_resident_regions: u32,
    pub tick_hz: u32,
    pub _reserved: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EidolithAionStatsV1 {
    pub abi_version: u32,
    pub struct_size: u32,
    pub tick: u64,
    pub state_hash: u64,
    pub active_capabilities: u32,
    pub lifecycle_state: u32,
    pub allocated_workers: u32,
    pub aegis_pressure_level: u32,
    pub aegis_reason_code: u32,
    pub atlas_resident_regions: u32,
    pub atlas_dirty_regions: u32,
    pub genesis_live_pop: u32,
    pub chronos_named_intact: u64,
    pub chronos_backlog_ticks: u64,
    pub entropy_h2o_total: u64,
    pub entropy_sediment_total: u64,
    pub tracked_total_bytes: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EidolithAionQuadV1 {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub u0: f32,
    pub v0: f32,
    pub u1: f32,
    pub v1: f32,
    pub tr: f32,
    pub tg: f32,
    pub tb: f32,
    pub ta: f32,
    pub br: f32,
    pub bg: f32,
    pub bb: f32,
    pub ba: f32,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EidolithAionBudgetV1 {
    pub profile: u32,
    pub pressure_level: u32,
    pub reason_code: u32,
    pub worker_target: u32,
    pub cache_bytes_budget: u64,
    pub prefetch_rings: u32,
    pub max_particles: u32,
    pub lumen_tier: u32,
    pub allow_post_fx: u32,
    pub allow_reflections: u32,
    pub oracle_sample_stride: u32,
    pub frame_budget_us: u64,
}

pub struct EidolithAionHandle {
    nexus: NexusEngine,
    aegis: AegisGovernor,
    last_budget: AegisBudgetDecision,
    oracle: OracleProfiler,
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    chronos: Option<ChronosWorld>,
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    atlas: Option<AtlasStreamer>,
    #[cfg(any(feature = "legacy-subsystems", feature = "renderer-only"))]
    lumen: Option<LumenAionPipeline>,
    #[cfg(feature = "legacy-subsystems")]
    entropy: Option<EntropyWorld>,
    #[cfg(feature = "legacy-subsystems")]
    genesis: Option<GenesisRuntime>,
}

fn map_nexus_err(e: NexusError) -> i32 {
    match e {
        NexusError::UnsupportedVersion => ERR_UNSUPPORTED_VER,
        NexusError::InvalidStructSize => ERR_BAD_STRUCT_SIZE,
        NexusError::MissingDependency { .. } => ERR_MISSING_DEP,
        NexusError::CapabilityUnavailable(_) => ERR_CAP_UNAVAILABLE,
        NexusError::InvalidCombination => ERR_INVALID_COMBO,
        NexusError::ThreadAffinityViolation => ERR_THREAD_AFFINITY,
        NexusError::InvalidState { .. } | NexusError::AlreadyShutDown => ERR_STATE,
        NexusError::BufferTooSmall { .. } => ERR_BUFFER_TOO_SMALL,
        NexusError::CorruptPayload => ERR_CORRUPT,
        _ => ERR_BAD_ARG,
    }
}

fn to_nexus_settings(cfg: &EidolithAionConfigV1) -> Result<NexusSettingsV1, i32> {
    if cfg.abi_version != EIDOLITH_AION_ABI_VERSION {
        return Err(ERR_UNSUPPORTED_VER);
    }
    if (cfg.struct_size as usize) < std::mem::size_of::<EidolithAionConfigV1>() {
        return Err(ERR_BAD_STRUCT_SIZE);
    }
    let prof = cfg.aegis_profile.min(255) as u8;
    let s = NexusSettingsV1 {
        version: cfg.abi_version,
        struct_size: NexusSettingsV1::EXPECTED_SIZE,
        world_seed: cfg.world_seed,
        world_width: cfg.world_width,
        world_height: cfg.world_height,
        requested_capabilities: CapabilityFlags(cfg.requested_capabilities),
        mode_flags: cfg.mode_flags,
        worker_count: cfg.worker_count,
        aegis_profile: prof,
        max_memory_bytes: cfg.max_memory_bytes,
        max_agents: cfg.max_agents,
        max_resident_regions: cfg.max_resident_regions,
        tick_hz: cfg.tick_hz,
    };
    s.validate().map_err(map_nexus_err)?;
    Ok(s)
}

#[no_mangle]
pub extern "C" fn eidolith_aion_abi_version_v1() -> u32 {
    EIDOLITH_AION_ABI_VERSION
}

/// # Safety
/// Output pointers must be valid when non-null.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_engine_version_v1(
    out_major: *mut u32,
    out_minor: *mut u32,
    out_patch: *mut u32,
) -> i32 {
    if out_major.is_null() || out_minor.is_null() || out_patch.is_null() {
        return ERR_NULL;
    }
    unsafe {
        *out_major = EIDOLITH_VERSION_MAJOR;
        *out_minor = EIDOLITH_VERSION_MINOR;
        *out_patch = EIDOLITH_VERSION_PATCH;
    }
    ERR_OK
}

#[no_mangle]
pub extern "C" fn eidolith_aion_compiled_capabilities_v1() -> u32 {
    CapabilityRegistry::compiled_capabilities().bits()
}

/// # Safety
/// `out_full_caps` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_required_dependencies_v1(
    requested_caps: u32,
    out_full_caps: *mut u32,
) -> i32 {
    if out_full_caps.is_null() {
        return ERR_NULL;
    }
    match CapabilityRegistry::resolve_dependencies(CapabilityFlags(requested_caps)) {
        Ok(full) => {
            unsafe { *out_full_caps = full.bits() };
            ERR_OK
        }
        Err(e) => map_nexus_err(e),
    }
}

/// # Safety
/// `config` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_validate_config_v1(
    config: *const EidolithAionConfigV1,
) -> i32 {
    if config.is_null() {
        return ERR_NULL;
    }
    let cfg = unsafe { &*config };
    match to_nexus_settings(cfg) {
        Ok(_) => ERR_OK,
        Err(code) => code,
    }
}

/// # Safety
/// `config` must point to a valid initialized `EidolithAionConfigV1`.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_create_v1(
    config: *const EidolithAionConfigV1,
) -> *mut EidolithAionHandle {
    if config.is_null() {
        return std::ptr::null_mut();
    }
    let res = catch_unwind(AssertUnwindSafe(|| {
        let cfg = unsafe { &*config };
        let settings = match to_nexus_settings(cfg) {
            Ok(s) => s,
            Err(_) => return std::ptr::null_mut(),
        };
        let nexus = match NexusEngine::initialize(settings) {
            Ok(n) => n,
            Err(_) => return std::ptr::null_mut(),
        };
        let caps = nexus.active_capabilities();
        let profile = AegisProfile::from_u8(settings.aegis_profile).unwrap_or(AegisProfile::Balanced);
        let mut aegis = AegisGovernor::new(profile, HostHardwareLimits::detect(settings.max_memory_bytes));
        let last_budget = aegis.evaluate(0, None, 0, 0);
        let oracle_on = caps.contains(CAP_ORACLE) && (settings.mode_flags & NEXUS_MODE_DIAGNOSTICS_ENABLED) != 0;
        let oracle = match OracleProfiler::new(oracle_on, 256, 1) {
            Ok(o) => o,
            Err(_) => return std::ptr::null_mut(),
        };

        #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
        let chronos = if caps.contains(CAP_CHRONOS) {
            let mut cc = ChronosConfig::standard(settings.world_seed);
            cc.allow_aggregation = (settings.mode_flags & NEXUS_MODE_ALLOW_AGGREGATION) != 0;
            cc.max_regions = (settings.max_resident_regions as usize).clamp(1, 16_384);
            ChronosWorld::new(cc).ok()
        } else {
            None
        };

        #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
        let atlas = if caps.contains(CAP_ATLAS) {
            let backend = std::sync::Arc::new(MemoryAtlasBackend::new());
            Some(AtlasStreamer::new(
                settings.world_seed,
                1,
                settings.worker_count.min(4) as usize,
                settings.max_memory_bytes.min(64 * 1024 * 1024) as usize,
                64,
                backend,
            ))
        } else {
            None
        };

        #[cfg(any(feature = "legacy-subsystems", feature = "renderer-only"))]
        let lumen = if caps.contains(CAP_LUMEN_II) {
            Some(LumenAionPipeline::new(320, 240, 2048, 8 * 1024 * 1024, 2 * 1024 * 1024))
        } else {
            None
        };

        #[cfg(feature = "legacy-subsystems")]
        let entropy = if caps.contains(CAP_ENTROPY) {
            EntropyWorld::new(
                settings.world_width.clamp(8, 32),
                settings.world_height.clamp(8, 32),
                EntropyGeometry::TopDownPlanar,
                EdgePolicy::ClosedReflective,
                16,
            )
            .ok()
        } else {
            None
        };

        #[cfg(feature = "legacy-subsystems")]
        let genesis = if caps.contains(CAP_GENESIS) {
            let mut gc = GenesisConfig::standard(settings.world_seed);
            gc.max_population = (settings.max_agents as usize).clamp(16, 256);
            let mut rt = GenesisRuntime::new(gc).ok();
            if let Some(ref mut g) = rt {
                g.add_habitat(HabitatState {
                    habitat_id: 1,
                    temp_c: 20.0,
                    moisture: 0.7,
                    hazard: 0.0,
                    food_stock: 500,
                    food_regen_per_tick: 50,
                    food_cap: 1000,
                    carrying_capacity: 24,
                    migrated_in: 0,
                    migrated_out: 0,
                    births: 0,
                    deaths: 0,
                });
                g.add_habitat(HabitatState {
                    habitat_id: 2,
                    temp_c: 22.0,
                    moisture: 0.65,
                    hazard: 0.0,
                    food_stock: 500,
                    food_regen_per_tick: 45,
                    food_cap: 1000,
                    carrying_capacity: 24,
                    migrated_in: 0,
                    migrated_out: 0,
                    births: 0,
                    deaths: 0,
                });
            }
            rt
        } else {
            None
        };

        Box::into_raw(Box::new(EidolithAionHandle {
            nexus,
            aegis,
            last_budget,
            oracle,
            #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
            chronos,
            #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
            atlas,
            #[cfg(any(feature = "legacy-subsystems", feature = "renderer-only"))]
            lumen,
            #[cfg(feature = "legacy-subsystems")]
            entropy,
            #[cfg(feature = "legacy-subsystems")]
            genesis,
        }))
    }));
    res.unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// `handle` must be null or uniquely owned.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_destroy_v1(handle: *mut EidolithAionHandle) {
    if handle.is_null() {
        return;
    }
    let _ = catch_unwind(AssertUnwindSafe(|| {
        drop(unsafe { Box::from_raw(handle) });
    }));
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_shutdown_v1(handle: *mut EidolithAionHandle) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        h.nexus.shutdown().map_err(map_nexus_err).map(|_| ERR_OK).unwrap_or_else(|e| e)
    }))
    .unwrap_or(ERR_PANIC)
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_cancel_v1(handle: *mut EidolithAionHandle) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        if let Err(e) = h.nexus.cancel_work() {
            return map_nexus_err(e);
        }
        #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
        if let Some(ref mut a) = h.atlas {
            a.advance_epoch_and_cancel_stale();
        }
        ERR_OK
    }))
    .unwrap_or(ERR_PANIC)
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_set_paused_v1(handle: *mut EidolithAionHandle, paused: u8) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        let res = if paused != 0 {
            h.aegis.on_pause();
            h.nexus.pause()
        } else {
            h.aegis.on_resume(0);
            h.nexus.resume()
        };
        res.map_err(map_nexus_err).map(|_| ERR_OK).unwrap_or_else(|e| e)
    }))
    .unwrap_or(ERR_PANIC)
}

#[allow(unused_variables, unused_mut)]
fn compute_combined_hash(h: &EidolithAionHandle) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    if let Some(ref c) = h.chronos {
        fnv1a_mix(&mut hash, &c.state_hash().to_le_bytes());
    }
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    if let Some(ref a) = h.atlas {
        fnv1a_mix(&mut hash, &a.state_hash().to_le_bytes());
    }
    #[cfg(feature = "legacy-subsystems")]
    if let Some(ref e) = h.entropy {
        fnv1a_mix(&mut hash, &e.state_hash().to_le_bytes());
    }
    #[cfg(feature = "legacy-subsystems")]
    if let Some(ref g) = h.genesis {
        fnv1a_mix(&mut hash, &g.state_hash().to_le_bytes());
    }
    hash
}

#[allow(unused_variables, unused_mut)]
fn compute_tracked_bytes(h: &EidolithAionHandle) -> u64 {
    let mut b = 0u64;
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    if let Some(ref c) = h.chronos { b = b.saturating_add(c.tracked_bytes() as u64); }
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    if let Some(ref a) = h.atlas { b = b.saturating_add((a.metrics.cache_bytes + a.metrics.dirty_bytes) as u64); }
    #[cfg(feature = "legacy-subsystems")]
    if let Some(ref e) = h.entropy { b = b.saturating_add(e.tracked_bytes() as u64); }
    #[cfg(feature = "legacy-subsystems")]
    if let Some(ref g) = h.genesis { b = b.saturating_add(g.tracked_bytes() as u64); }
    b
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_step_v1(handle: *mut EidolithAionHandle) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        if let Err(e) = h.nexus.check_thread_affinity() {
            return map_nexus_err(e);
        }
        let t_total = Instant::now();
        let mut timings = SubsystemTimingsUs::default();

        #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
        let mut backlog = 0u64;
        #[cfg(not(any(feature = "legacy-subsystems", feature = "minimal-headless")))]
        let backlog = 0u64;

        #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
        if let Some(ref mut c) = h.chronos {
            let t0 = Instant::now();
            if let Ok(s) = c.step_tick(None) {
                backlog = s.remaining_backlog_ticks;
            }
            timings.chronos_us = t0.elapsed().as_micros() as u64;
        }
        #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
        if let Some(ref mut a) = h.atlas {
            let t0 = Instant::now();
            let _ = a.poll(8);
            timings.atlas_us = t0.elapsed().as_micros() as u64;
        }
        #[cfg(feature = "legacy-subsystems")]
        if let Some(ref mut e) = h.entropy {
            let t0 = Instant::now();
            let _ = e.step_tick(None);
            timings.entropy_us = t0.elapsed().as_micros() as u64;
        }
        #[cfg(feature = "legacy-subsystems")]
        if let Some(ref mut g) = h.genesis {
            let t0 = Instant::now();
            let _ = g.step_tick();
            timings.genesis_us = t0.elapsed().as_micros() as u64;
        }

        let tracked = compute_tracked_bytes(h);
        h.nexus.record_tracked_bytes(tracked);
        let sub_hash = compute_combined_hash(h);
        let snap = match h.nexus.advance_tick(sub_hash) {
            Ok(s) => s,
            Err(e) => return map_nexus_err(e),
        };
        timings.total_tick_us = t_total.elapsed().as_micros() as u64;
        h.oracle.record_tick(OracleTickRecord {
            tick: snap.tick,
            state_hash: snap.state_hash,
            timings,
            tracked_alloc_bytes: snap.tracked_bytes,
            simulation_backlog_ticks: backlog,
            aegis_profile_u8: h.last_budget.profile as u8,
            aegis_reason_u8: h.last_budget.reason as u8,
            gpu_timestamp_us: MetricValue::Unavailable("no_gpu_timestamp_query"),
            present_fps: MetricValue::Unavailable("no_swapchain_present_timestamps"),
            ..Default::default()
        });
        ERR_OK
    }))
    .unwrap_or(ERR_PANIC)
}

// --- CHRONOS ---

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_chronos_set_observer_v1(
    handle: *mut EidolithAionHandle,
    observer_id: u64,
    x: i32,
    y: i32,
    full_r: i32,
    red_r: i32,
    agg_r: i32,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut c) = h.chronos else { return ERR_CAP_UNAVAILABLE; };
            c.set_observers(vec![InterestPoint {
                observer_id,
                x,
                y,
                full_radius_chunks: full_r.max(0),
                reduced_radius_chunks: red_r.max(full_r.max(0)),
                aggregate_radius_chunks: agg_r.max(red_r.max(0)),
            }]);
            ERR_OK
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(any(feature = "legacy-subsystems", feature = "minimal-headless")))]
    {
        let _ = (observer_id, x, y, full_r, red_r, agg_r);
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_chronos_spawn_entity_v1(
    handle: *mut EidolithAionHandle,
    entity_id: u64,
    chunk_x: i32,
    chunk_y: i32,
    is_named: u8,
    energy: i64,
    payload_tag: u64,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut c) = h.chronos else { return ERR_CAP_UNAVAILABLE; };
            match c.spawn_entity(
                ChunkCoord { x: chunk_x, y: chunk_y },
                ChronosEntity {
                    id: EntityId(entity_id),
                    is_named: is_named != 0,
                    species_id: 1,
                    lineage_id: 0,
                    energy,
                    irreversible_flags: 0,
                    payload_tag,
                    local_x: 0,
                    local_y: 0,
                },
            ) {
                Ok(()) => ERR_OK,
                Err(_) => ERR_FULL,
            }
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(any(feature = "legacy-subsystems", feature = "minimal-headless")))]
    {
        let _ = (entity_id, chunk_x, chunk_y, is_named, energy, payload_tag);
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_chronos_set_region_override_v1(
    handle: *mut EidolithAionHandle,
    chunk_x: i32,
    chunk_y: i32,
    has_override: u8,
    tier: u8,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut c) = h.chronos else { return ERR_CAP_UNAVAILABLE; };
            let ov = if has_override == 0 {
                None
            } else {
                match tier {
                    0 => Some(FidelityTier::Full),
                    1 => Some(FidelityTier::Reduced),
                    2 => Some(FidelityTier::Dormant),
                    3 => Some(FidelityTier::RegionalAggregate),
                    _ => return ERR_BAD_ARG,
                }
            };
            if c.set_region_override(ChunkCoord { x: chunk_x, y: chunk_y }, ov).is_ok() {
                ERR_OK
            } else {
                ERR_FULL
            }
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(any(feature = "legacy-subsystems", feature = "minimal-headless")))]
    {
        let _ = (chunk_x, chunk_y, has_override, tier);
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_chronos_schedule_event_v1(
    handle: *mut EidolithAionHandle,
    chunk_x: i32,
    chunk_y: i32,
    due_tick: u64,
    entity_id: u64,
    kind: u16,
    payload: i64,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut c) = h.chronos else { return ERR_CAP_UNAVAILABLE; };
            match c.schedule_deferred_event(
                ChunkCoord { x: chunk_x, y: chunk_y },
                due_tick,
                EntityId(entity_id),
                kind,
                payload,
            ) {
                Ok(_) => ERR_OK,
                Err(_) => ERR_FULL,
            }
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(any(feature = "legacy-subsystems", feature = "minimal-headless")))]
    {
        let _ = (chunk_x, chunk_y, due_tick, entity_id, kind, payload);
        ERR_CAP_UNAVAILABLE
    }
}

// --- ATLAS ---

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_atlas_request_region_v1(
    handle: *mut EidolithAionHandle,
    rx: i32,
    ry: i32,
    priority: u8,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut a) = h.atlas else { return ERR_CAP_UNAVAILABLE; };
            let pr = match priority {
                0 => AtlasRequestPriority::CriticalVisible,
                1 => AtlasRequestPriority::ImmediateCollision,
                2 => AtlasRequestPriority::MotionPrefetch,
                _ => AtlasRequestPriority::BackgroundSpeculative,
            };
            match a.request_region(AtlasRegionKey { rx, ry }, pr) {
                Ok(_) => ERR_OK,
                Err(_) => ERR_BAD_ARG,
            }
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(any(feature = "legacy-subsystems", feature = "minimal-headless")))]
    {
        let _ = (rx, ry, priority);
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_atlas_apply_edit_v1(
    handle: *mut EidolithAionHandle,
    tx: i64,
    ty: i64,
    material_id: u16,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut a) = h.atlas else { return ERR_CAP_UNAVAILABLE; };
            match a.apply_edit(tx, ty, material_id) {
                Ok(_) => ERR_OK,
                Err(_) => ERR_BAD_ARG,
            }
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(any(feature = "legacy-subsystems", feature = "minimal-headless")))]
    {
        let _ = (tx, ty, material_id);
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// `handle` and `out_published` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_atlas_poll_v1(
    handle: *mut EidolithAionHandle,
    budget: usize,
    out_published: *mut u32,
) -> i32 {
    if handle.is_null() || out_published.is_null() { return ERR_NULL; }
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut a) = h.atlas else { return ERR_CAP_UNAVAILABLE; };
            let n = a.poll(budget) as u32;
            unsafe { *out_published = n };
            ERR_OK
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(any(feature = "legacy-subsystems", feature = "minimal-headless")))]
    {
        let _ = budget;
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// `handle` and `out_flushed` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_atlas_checkpoint_v1(
    handle: *mut EidolithAionHandle,
    out_flushed: *mut u32,
) -> i32 {
    if handle.is_null() || out_flushed.is_null() { return ERR_NULL; }
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut a) = h.atlas else { return ERR_CAP_UNAVAILABLE; };
            match a.flush_dirty_deltas() {
                Ok(n) => {
                    h.oracle.record_save();
                    unsafe { *out_flushed = n as u32 };
                    ERR_OK
                }
                Err(_) => ERR_FULL,
            }
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(any(feature = "legacy-subsystems", feature = "minimal-headless")))]
    {
        ERR_CAP_UNAVAILABLE
    }
}

// --- AEGIS Governor ---

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_aegis_set_profile_v1(
    handle: *mut EidolithAionHandle,
    profile: u32,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    let Some(p) = AegisProfile::from_u8(profile.min(255) as u8) else {
        return ERR_BAD_ARG;
    };
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        h.aegis.set_profile(p);
        h.last_budget = h.aegis.evaluate(0, None, 0, 0);
        ERR_OK
    }))
    .unwrap_or(ERR_PANIC)
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_aegis_report_telemetry_v1(
    handle: *mut EidolithAionHandle,
    now_us: u64,
    has_mem: u8,
    mem_permille: u16,
    has_thermal: u8,
    thermal_severity: u8,
    has_cpu: u8,
    cpu_us: u64,
    display_hz: u32,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        let tel = HostTelemetryInput {
            timestamp_us: now_us,
            memory_pressure_permille: (has_mem != 0).then_some(mem_permille),
            cpu_time_us: (has_cpu != 0).then_some(cpu_us),
            thermal: (has_thermal != 0).then_some(ThermalState::from_android_severity(thermal_severity)),
            display_hz: (display_hz > 0).then_some(display_hz),
            ..Default::default()
        };
        let d = h.aegis.evaluate(now_us, Some(tel), 0, compute_tracked_bytes(h));
        h.last_budget = d;
        h.oracle.set_sample_stride(d.oracle_sample_stride);
        ERR_OK
    }))
    .unwrap_or(ERR_PANIC)
}

/// # Safety
/// `handle` and `out_budget` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_aegis_get_budget_v1(
    handle: *const EidolithAionHandle,
    out_budget: *mut EidolithAionBudgetV1,
) -> i32 {
    if handle.is_null() || out_budget.is_null() { return ERR_NULL; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &*handle };
        let d = h.last_budget;
        unsafe {
            *out_budget = EidolithAionBudgetV1 {
                profile: d.profile as u32,
                pressure_level: u32::from(d.pressure_level),
                reason_code: d.reason as u32,
                worker_target: d.worker_target,
                cache_bytes_budget: d.cache_bytes_budget,
                prefetch_rings: u32::from(d.prefetch_rings),
                max_particles: d.max_particles,
                lumen_tier: u32::from(d.lumen_tier),
                allow_post_fx: u32::from(d.allow_post_fx),
                allow_reflections: u32::from(d.allow_reflections),
                oracle_sample_stride: d.oracle_sample_stride,
                frame_budget_us: d.frame_budget_us,
            };
        }
        ERR_OK
    }))
    .unwrap_or(ERR_PANIC)
}

// --- LUMEN II ---

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_lumen_configure_v1(
    handle: *mut EidolithAionHandle,
    quality_tier: u8,
    shadows: u8,
    fog_weather: u8,
    reflections: u8,
    parallax: u8,
    post_fx: u8,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    #[cfg(any(feature = "legacy-subsystems", feature = "renderer-only"))]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut l) = h.lumen else { return ERR_CAP_UNAVAILABLE; };
            l.config.quality_tier = quality_tier.min(3);
            l.config.shadows = shadows != 0;
            l.config.layered_fog_weather = fog_weather != 0;
            l.config.water_reflections = reflections != 0;
            l.config.parallax = parallax != 0;
            l.config.post_processing = post_fx != 0;
            l.clear_submissions();
            ERR_OK
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(any(feature = "legacy-subsystems", feature = "renderer-only")))]
    {
        let _ = (quality_tier, shadows, fog_weather, reflections, parallax, post_fx);
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn eidolith_aion_lumen_submit_light_v1(
    handle: *mut EidolithAionHandle,
    x: f32, y: f32, radius: f32, r: f32, g: f32, b: f32, intensity: f32,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    #[cfg(any(feature = "legacy-subsystems", feature = "renderer-only"))]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut l) = h.lumen else { return ERR_CAP_UNAVAILABLE; };
            l.submit_light(AionLight { x, y, radius, rgb: [r, g, b], intensity });
            ERR_OK
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(any(feature = "legacy-subsystems", feature = "renderer-only")))]
    {
        let _ = (x, y, radius, r, g, b, intensity);
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn eidolith_aion_lumen_submit_sprite_v1(
    handle: *mut EidolithAionHandle,
    tex_id: u32, layer: u8,
    x: f32, y: f32, w: f32, h_: f32,
    r: f32, g: f32, b: f32, a: f32, flags: u32,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    #[cfg(any(feature = "legacy-subsystems", feature = "renderer-only"))]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut l) = h.lumen else { return ERR_CAP_UNAVAILABLE; };
            l.submit_sprite(SpriteSubmission { tex_id, layer, x, y, w, h: h_, rgba: [r, g, b, a], flags });
            ERR_OK
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(any(feature = "legacy-subsystems", feature = "renderer-only")))]
    {
        let _ = (tex_id, layer, x, y, w, h_, r, g, b, a, flags);
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// `out_count` must be valid; `out_quads` may be null for capacity query.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn eidolith_aion_lumen_build_frame_v1(
    handle: *mut EidolithAionHandle,
    view_w: f32, view_h: f32, cam_x: f32, cam_y: f32, water_y: f32,
    out_quads: *mut EidolithAionQuadV1, quad_cap: usize, out_count: *mut usize,
) -> i32 {
    if handle.is_null() || out_count.is_null() { return ERR_NULL; }
    #[cfg(any(feature = "legacy-subsystems", feature = "renderer-only"))]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut l) = h.lumen else { return ERR_CAP_UNAVAILABLE; };
            l.handle_resize(view_w.max(1.0) as u32, view_h.max(1.0) as u32, 0);
            let quads: &[LumenQuadInstance] = l.build_frame_packets(
                cam_x,
                cam_y,
                EnvWeights::default(),
                Some(water_y),
                &[],
                0.016,
            );
            unsafe { *out_count = quads.len() };
            if out_quads.is_null() {
                return ERR_OK;
            }
            if quad_cap < quads.len() {
                return ERR_BUFFER_TOO_SMALL;
            }
            let dst = unsafe { std::slice::from_raw_parts_mut(out_quads, quads.len()) };
            for (d, s) in dst.iter_mut().zip(quads.iter()) {
                *d = EidolithAionQuadV1 {
                    x0: s.x0, y0: s.y0, x1: s.x1, y1: s.y1,
                    u0: s.u0, v0: s.v0, u1: s.u1, v1: s.v1,
                    tr: s.tr, tg: s.tg, tb: s.tb, ta: s.ta,
                    br: s.br, bg: s.bg, bb: s.bb, ba: s.ba,
                    flags: s.flags,
                };
            }
            ERR_OK
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(any(feature = "legacy-subsystems", feature = "renderer-only")))]
    {
        let _ = (view_w, view_h, cam_x, cam_y, water_y, out_quads, quad_cap);
        ERR_CAP_UNAVAILABLE
    }
}

// --- GENESIS ALife ---

/// # Safety
/// `handle` and `out_org_id` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_genesis_spawn_founder_v1(
    handle: *mut EidolithAionHandle,
    habitat_id: u32, role: u8, energy: i64, forage_eff: f32, thermal_opt_c: f32,
    out_org_id: *mut u64,
) -> i32 {
    if handle.is_null() || out_org_id.is_null() { return ERR_NULL; }
    #[cfg(feature = "legacy-subsystems")]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut g) = h.genesis else { return ERR_CAP_UNAVAILABLE; };
            let tr = match role { 1 => TrophicRole::Omnivore, 2 => TrophicRole::Predator, _ => TrophicRole::Herbivore };
            match g.spawn_founder(habitat_id, tr, energy, forage_eff, thermal_opt_c) {
                Ok(id) => { unsafe { *out_org_id = id }; ERR_OK }
                Err(_) => ERR_FULL,
            }
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(feature = "legacy-subsystems"))]
    {
        let _ = (habitat_id, role, energy, forage_eff, thermal_opt_c);
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_genesis_set_adaptation_v1(
    handle: *mut EidolithAionHandle, enable_learning: u8, max_learners: u32,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    #[cfg(feature = "legacy-subsystems")]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut g) = h.genesis else { return ERR_CAP_UNAVAILABLE; };
            g.set_adaptation_mode(if enable_learning != 0 {
                GenesisAdaptationMode::BoundedAdaptation {
                    max_learners_per_tick: max_learners as usize,
                    max_edge_updates_per_tick: 128,
                }
            } else {
                GenesisAdaptationMode::FrozenModelFallback
            });
            ERR_OK
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(feature = "legacy-subsystems"))]
    {
        let _ = (enable_learning, max_learners);
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// All output pointers must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_genesis_stats_v1(
    handle: *const EidolithAionHandle,
    out_live_pop: *mut u32, out_max_gen: *mut u32,
    out_births: *mut u64, out_migrations: *mut u64,
) -> i32 {
    if handle.is_null() || out_live_pop.is_null() || out_max_gen.is_null()
        || out_births.is_null() || out_migrations.is_null() {
        return ERR_NULL;
    }
    #[cfg(feature = "legacy-subsystems")]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &*handle };
            let Some(ref g) = h.genesis else { return ERR_CAP_UNAVAILABLE; };
            let max_g = g.organisms().values().map(|o| o.generation).max().unwrap_or(0);
            unsafe {
                *out_live_pop = g.live_count() as u32;
                *out_max_gen = max_g;
                *out_births = g.births_total;
                *out_migrations = g.migrations_total;
            }
            ERR_OK
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(feature = "legacy-subsystems"))]
    {
        ERR_CAP_UNAVAILABLE
    }
}

// --- ENTROPY ---

/// # Safety
/// `handle` must be valid.
#[no_mangle]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn eidolith_aion_entropy_set_cell_v1(
    handle: *mut EidolithAionHandle,
    x: i32, y: i32, elevation_cm: i32, water_mu: u32,
    soil_moisture_mu: u16, fuel_mu: u16, material: u8, burning: u8,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    #[cfg(feature = "legacy-subsystems")]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut e) = h.entropy else { return ERR_CAP_UNAVAILABLE; };
            let Some(mat) = EntropyMaterial::from_u8(material) else { return ERR_BAD_ARG; };
            let cell = EntropyCell {
                elevation_cm,
                water_mu,
                soil_moisture_mu,
                fuel_mu,
                material: mat,
                burning: burning != 0,
                ..Default::default()
            };
            if e.set_cell(x, y, cell).is_ok() { ERR_OK } else { ERR_BAD_ARG }
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(feature = "legacy-subsystems"))]
    {
        let _ = (x, y, elevation_cm, water_mu, soil_moisture_mu, fuel_mu, material, burning);
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_entropy_set_field_source_v1(
    handle: *mut EidolithAionHandle, x: i32, y: i32, channel: u32, value: u16,
) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    #[cfg(feature = "legacy-subsystems")]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &mut *handle };
            let Some(ref mut e) = h.entropy else { return ERR_CAP_UNAVAILABLE; };
            if e.inject_field(x, y, channel as usize, value).is_ok() { ERR_OK } else { ERR_BAD_ARG }
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(feature = "legacy-subsystems"))]
    {
        let _ = (x, y, channel, value);
        ERR_CAP_UNAVAILABLE
    }
}

/// # Safety
/// All output pointers must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_entropy_ledger_v1(
    handle: *const EidolithAionHandle,
    out_h2o_total: *mut u64, out_sediment_total: *mut u64,
    out_field_neutralized: *mut u64, out_collapses: *mut u64,
) -> i32 {
    if handle.is_null() || out_h2o_total.is_null() || out_sediment_total.is_null()
        || out_field_neutralized.is_null() || out_collapses.is_null() {
        return ERR_NULL;
    }
    #[cfg(feature = "legacy-subsystems")]
    {
        catch_unwind(AssertUnwindSafe(|| {
            let h = unsafe { &*handle };
            let Some(ref e) = h.entropy else { return ERR_CAP_UNAVAILABLE; };
            unsafe {
                *out_h2o_total = e.total_h2o_mu();
                *out_sediment_total = e.total_sediment_mu();
                *out_field_neutralized = e.ledger.field_neutralized_total;
                *out_collapses = e.ledger.structural_collapses;
            }
            ERR_OK
        }))
        .unwrap_or(ERR_PANIC)
    }
    #[cfg(not(feature = "legacy-subsystems"))]
    {
        ERR_CAP_UNAVAILABLE
    }
}

// --- NEXUS Stats & Checkpoints ---

/// # Safety
/// `handle` and `out_stats` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_snapshot_stats_v1(
    handle: *const EidolithAionHandle,
    out_stats: *mut EidolithAionStatsV1,
) -> i32 {
    if handle.is_null() || out_stats.is_null() { return ERR_NULL; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &*handle };
        let snap = h.nexus.capture_snapshot();
        #[allow(unused_mut)]
        let mut s = EidolithAionStatsV1 {
            abi_version: EIDOLITH_AION_ABI_VERSION,
            struct_size: std::mem::size_of::<EidolithAionStatsV1>() as u32,
            tick: snap.tick,
            state_hash: snap.state_hash,
            active_capabilities: snap.active_capabilities.bits(),
            lifecycle_state: snap.lifecycle as u32,
            allocated_workers: snap.allocated_workers,
            aegis_pressure_level: u32::from(h.last_budget.pressure_level),
            aegis_reason_code: h.last_budget.reason as u32,
            atlas_resident_regions: 0,
            atlas_dirty_regions: 0,
            genesis_live_pop: 0,
            chronos_named_intact: 0,
            chronos_backlog_ticks: 0,
            entropy_h2o_total: 0,
            entropy_sediment_total: 0,
            tracked_total_bytes: snap.tracked_bytes,
        };
        #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
        if let Some(ref a) = h.atlas {
            s.atlas_resident_regions = a.metrics.resident_regions as u32;
            s.atlas_dirty_regions = a.metrics.dirty_regions as u32;
        }
        #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
        if let Some(ref c) = h.chronos {
            s.chronos_named_intact = c.named_identity_count() as u64;
        }
        #[cfg(feature = "legacy-subsystems")]
        if let Some(ref g) = h.genesis {
            s.genesis_live_pop = g.live_count() as u32;
        }
        #[cfg(feature = "legacy-subsystems")]
        if let Some(ref e) = h.entropy {
            s.entropy_h2o_total = e.total_h2o_mu();
            s.entropy_sediment_total = e.total_sediment_mu();
        }
        unsafe { *out_stats = s };
        ERR_OK
    }))
    .unwrap_or(ERR_PANIC)
}

#[allow(unused_variables, unused_mut)]
fn encode_aion_bundle(h: &EidolithAionHandle) -> Result<Vec<u8>, i32> {
    let mut sections: Vec<(u8, Vec<u8>)> = Vec::new();
    #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
    if let Some(ref c) = h.chronos {
        sections.push((1, c.encode_chr1().map_err(|_| ERR_CORRUPT)?));
    }
    #[cfg(feature = "legacy-subsystems")]
    if let Some(ref e) = h.entropy {
        sections.push((2, e.encode_ent1().map_err(|_| ERR_CORRUPT)?));
    }
    #[cfg(feature = "legacy-subsystems")]
    if let Some(ref g) = h.genesis {
        sections.push((3, g.encode_gns2().map_err(|_| ERR_CORRUPT)?));
    }
    let mut out = Vec::with_capacity(64 + sections.iter().map(|(_, b)| b.len() + 8).sum::<usize>());
    out.extend_from_slice(AION_CK_MAGIC);
    out.extend_from_slice(&AION_CK_VERSION.to_le_bytes());
    out.extend_from_slice(&(sections.len() as u16).to_le_bytes());
    for (tag, blob) in sections {
        out.push(tag);
        out.extend_from_slice(&(blob.len() as u32).to_le_bytes());
        out.extend_from_slice(&blob);
    }
    let crc = crc32_ieee(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    Ok(out)
}

/// # Safety
/// `out_len` must be valid; `out_bytes` may be null for capacity query.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_encode_checkpoint_v1(
    handle: *const EidolithAionHandle,
    out_bytes: *mut u8,
    byte_cap: usize,
    out_len: *mut usize,
) -> i32 {
    if handle.is_null() || out_len.is_null() { return ERR_NULL; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &*handle };
        let bytes = match encode_aion_bundle(h) {
            Ok(b) => b,
            Err(c) => return c,
        };
        unsafe { *out_len = bytes.len() };
        if out_bytes.is_null() {
            return ERR_OK;
        }
        if byte_cap < bytes.len() {
            return ERR_BUFFER_TOO_SMALL;
        }
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out_bytes, bytes.len()) };
        ERR_OK
    }))
    .unwrap_or(ERR_PANIC)
}

/// # Safety
/// `handle` and `bytes` must be valid for `byte_len` bytes.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_restore_checkpoint_v1(
    handle: *mut EidolithAionHandle,
    bytes: *const u8,
    byte_len: usize,
) -> i32 {
    if handle.is_null() || bytes.is_null() { return ERR_NULL; }
    if !(12..=64 * 1024 * 1024).contains(&byte_len) { return ERR_CORRUPT; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        let raw = unsafe { std::slice::from_raw_parts(bytes, byte_len) };
        let body = &raw[..byte_len - 4];
        let exp_crc = u32::from_le_bytes(raw[byte_len - 4..].try_into().unwrap());
        if crc32_ieee(body) != exp_crc || &body[0..4] != AION_CK_MAGIC {
            return ERR_CORRUPT;
        }
        let ver = u16::from_le_bytes([body[4], body[5]]);
        if ver != AION_CK_VERSION { return ERR_UNSUPPORTED_VER; }
        let sec_count = u16::from_le_bytes([body[6], body[7]]) as usize;
        let mut p = 8usize;
        #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
        let mut staged_chronos: Option<ChronosWorld> = None;
        #[cfg(feature = "legacy-subsystems")]
        let mut staged_entropy: Option<EntropyWorld> = None;
        #[cfg(feature = "legacy-subsystems")]
        let mut staged_genesis: Option<GenesisRuntime> = None;
        #[cfg_attr(
            not(any(feature = "legacy-subsystems", feature = "minimal-headless")),
            allow(clippy::never_loop)
        )]
        for _ in 0..sec_count {
            if p + 5 > body.len() { return ERR_CORRUPT; }
            let tag = body[p];
            let slen = u32::from_le_bytes(body[p + 1..p + 5].try_into().unwrap()) as usize;
            p += 5;
            if p.checked_add(slen).map_or(true, |e| e > body.len()) { return ERR_CORRUPT; }
            #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
            let slice = &body[p..p + slen];
            p += slen;
            #[cfg(not(any(feature = "legacy-subsystems", feature = "minimal-headless")))]
            let _ = p;
            match tag {
                #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
                1 => { staged_chronos = Some(match ChronosWorld::decode_chr1(slice) { Ok(v) => v, Err(_) => return ERR_CORRUPT }); }
                #[cfg(feature = "legacy-subsystems")]
                2 => { staged_entropy = Some(match EntropyWorld::decode_ent1(slice) { Ok(v) => v, Err(_) => return ERR_CORRUPT }); }
                #[cfg(feature = "legacy-subsystems")]
                3 => { staged_genesis = Some(match GenesisRuntime::decode_gns2(slice) { Ok(v) => v, Err(_) => return ERR_CORRUPT }); }
                _ => return ERR_CORRUPT,
            }
        }
        if p != body.len() { return ERR_CORRUPT; }
        // Commit all staged sections atomically after full validation.
        #[cfg(any(feature = "legacy-subsystems", feature = "minimal-headless"))]
        if let Some(c) = staged_chronos { h.chronos = Some(c); }
        #[cfg(feature = "legacy-subsystems")]
        if let Some(e) = staged_entropy { h.entropy = Some(e); }
        #[cfg(feature = "legacy-subsystems")]
        if let Some(g) = staged_genesis { h.genesis = Some(g); }
        h.oracle.record_load();
        ERR_OK
    }))
    .unwrap_or(ERR_PANIC)
}

// --- ORACLE ---

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_oracle_set_enabled_v1(handle: *mut EidolithAionHandle, enabled: u8) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        h.oracle.set_enabled(enabled != 0);
        ERR_OK
    }))
    .unwrap_or(ERR_PANIC)
}

/// # Safety
/// `handle` must be valid.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_oracle_reset_v1(handle: *mut EidolithAionHandle) -> i32 {
    if handle.is_null() { return ERR_NULL; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        h.oracle.reset_counters();
        ERR_OK
    }))
    .unwrap_or(ERR_PANIC)
}

/// # Safety
/// `out_len` must be valid; `out_utf8` may be null for capacity query.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_oracle_export_json_v1(
    handle: *mut EidolithAionHandle, out_utf8: *mut u8, cap: usize, out_len: *mut usize,
) -> i32 {
    if handle.is_null() || out_len.is_null() { return ERR_NULL; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        let s = h.nexus.settings();
        let replay = OracleReplaySettings {
            schema_version: ORACLE_SCHEMA_VERSION,
            scenario_id: "c_abi_session",
            seed: s.world_seed,
            workers: s.worker_count,
            aegis_profile: s.aegis_profile,
            capability_mask: h.nexus.active_capabilities().bits(),
            git_sha: "0.6.0-aion",
            hardware_class: std::env::consts::ARCH,
        };
        let text = match h.oracle.export_oracle_json(&replay, 256 * 1024) {
            Ok(t) => t,
            Err(_) => return ERR_FULL,
        };
        let b = text.as_bytes();
        unsafe { *out_len = b.len() };
        if out_utf8.is_null() { return ERR_OK; }
        if cap < b.len() { return ERR_BUFFER_TOO_SMALL; }
        unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), out_utf8, b.len()) };
        ERR_OK
    }))
    .unwrap_or(ERR_PANIC)
}

/// # Safety
/// `out_len` must be valid; `out_utf8` may be null for capacity query.
#[no_mangle]
pub unsafe extern "C" fn eidolith_aion_oracle_export_csv_v1(
    handle: *mut EidolithAionHandle, out_utf8: *mut u8, cap: usize, out_len: *mut usize,
) -> i32 {
    if handle.is_null() || out_len.is_null() { return ERR_NULL; }
    catch_unwind(AssertUnwindSafe(|| {
        let h = unsafe { &mut *handle };
        let text = match h.oracle.export_oracle_csv(256 * 1024) {
            Ok(t) => t,
            Err(_) => return ERR_FULL,
        };
        let b = text.as_bytes();
        unsafe { *out_len = b.len() };
        if out_utf8.is_null() { return ERR_OK; }
        if cap < b.len() { return ERR_BUFFER_TOO_SMALL; }
        unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), out_utf8, b.len()) };
        ERR_OK
    }))
    .unwrap_or(ERR_PANIC)
}
