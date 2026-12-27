//! EIDOLITH Engine — From mathematics, worlds emerge.
#![forbid(unsafe_code)]

// Core & AION System VII / VIII foundations (always minimal, zero external deps).
#[cfg(feature = "aegis-resource")]
pub mod aegis_governor;
#[cfg(feature = "atlas")]
pub mod atlas;
#[cfg(feature = "chronos")]
pub mod chronos;
pub mod chunk;
#[cfg(feature = "entropy")]
pub mod entropy;
#[cfg(feature = "genesis-alife")]
pub mod genesis_alife;
#[cfg(feature = "lumen-render")]
pub mod lumen_aion;
pub mod nexus;
pub mod oracle;
pub mod velocity;

// Existing runtime integrity & parallelism primitives used across minimal/full builds.
pub mod aegis;
pub mod parallel;

// Legacy/existing subsystems preserved 100% intact when `legacy-subsystems` (default) is active.
#[cfg(feature = "legacy-subsystems")]
pub mod agent_budget;
#[cfg(feature = "legacy-subsystems")]
pub mod biosphere_v2;
#[cfg(feature = "legacy-subsystems")]
pub mod boss_engine;
#[cfg(feature = "legacy-subsystems")]
pub mod cataclysm;
#[cfg(feature = "legacy-subsystems")]
pub mod combat;
#[cfg(feature = "legacy-subsystems")]
pub mod content_pack;
#[cfg(feature = "legacy-subsystems")]
pub mod cortex;
#[cfg(feature = "legacy-subsystems")]
pub mod ecosystem;
#[cfg(any(feature = "legacy-subsystems", feature = "lumen-render"))]
pub mod frame;
#[cfg(feature = "legacy-subsystems")]
pub mod genesis;
#[cfg(feature = "legacy-subsystems")]
pub mod hereditas;
#[cfg(any(feature = "legacy-subsystems", feature = "chronos"))]
pub mod hyperion;
#[cfg(feature = "legacy-subsystems")]
pub mod infinitum_expedition;
#[cfg(feature = "legacy-subsystems")]
pub mod kinetic;
#[cfg(feature = "legacy-subsystems")]
pub mod kinetic_bodies;
#[cfg(feature = "legacy-subsystems")]
pub mod kinetics_v2;
#[cfg(feature = "legacy-subsystems")]
pub mod living_terrain;
#[cfg(feature = "legacy-subsystems")]
pub mod lumen_atmosphere;
#[cfg(feature = "legacy-subsystems")]
pub mod lumen_v2;
#[cfg(feature = "legacy-subsystems")]
pub mod mnemosyne;
#[cfg(feature = "legacy-subsystems")]
pub mod noosphere_checkpoint;
#[cfg(feature = "legacy-subsystems")]
pub mod noosphere_learning;
#[cfg(feature = "legacy-subsystems")]
pub mod noosphere_neural;
#[cfg(feature = "legacy-subsystems")]
pub mod noosphere_telemetry;
#[cfg(feature = "legacy-subsystems")]
pub mod projectiles;
#[cfg(any(feature = "legacy-subsystems", feature = "lumen-render"))]
pub mod render_cache;
#[cfg(feature = "legacy-subsystems")]
pub mod resonance;
#[cfg(feature = "legacy-subsystems")]
pub mod resonance_acoustics;
#[cfg(feature = "legacy-subsystems")]
pub mod runtime;
#[cfg(feature = "legacy-subsystems")]
pub mod sentinel;
#[cfg(feature = "legacy-subsystems")]
pub mod strata;
#[cfg(feature = "legacy-subsystems")]
pub mod synapse;
/// Gameplay and VSPR persistence adapter for the original integration.
#[cfg(feature = "vesperwake-adapter")]
pub mod vesper_world;
#[cfg(feature = "legacy-subsystems")]
pub mod visibility;
#[cfg(feature = "legacy-subsystems")]
pub mod worldforge;
