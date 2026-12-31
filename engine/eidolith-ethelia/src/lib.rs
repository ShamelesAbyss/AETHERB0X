//! EIDOLITH — Operation Ethelia: The Infinite Bestiary.
//!
//! Pure safe Rust (`#![forbid(unsafe_code)]`), zero external crate dependencies,
//! MSRV 1.70+. Opt-in standalone sibling crate building atop `eidolith` v0.7.0
//! and `eidolith-prometheus` v0.7.0 without mutating either core crate.

#![forbid(unsafe_code)]

pub mod anatomy;
pub mod behavior;
pub mod bio_sonora;
pub mod blueprint;
pub mod chroma_bio;
pub mod ecosystem_sim;
pub mod error;
pub mod foundry;
pub mod locomotion;
pub mod metrics;
pub mod observatory;
pub mod png_fast;
pub mod taxonomy;

pub use error::EtheliaError;

/// Generator version stamp emitted in portable creature packages, manifests, and reports.
pub const ETHELIA_VERSION: &str = "ethelia-0.8.0";
/// Schema version for deterministic seed streams and blueprint serialization.
pub const ETHELIA_SCHEMA_VERSION: u16 = 1;
