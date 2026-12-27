# AGENTS.md — EIDOLITH Handoff Guide

- **Current release**: `v0.6.0 — AION` (unified modular engine, 8 coordinated systems, C11/C++17 SDK)
- **Canonical ledger**: [docs/aion/AION-ACCEPTANCE-LEDGER.md](docs/aion/AION-ACCEPTANCE-LEDGER.md)
- **Architecture & feature matrix**: [docs/aion/AION-ARCHITECTURE-AND-FEATURE-MATRIX.md](docs/aion/AION-ARCHITECTURE-AND-FEATURE-MATRIX.md)
- **API reference**: [docs/aion/AION-API-REFERENCE.md](docs/aion/AION-API-REFERENCE.md)
- **Benchmarks & soaks**: [docs/aion/AION-BENCHMARKS.md](docs/aion/AION-BENCHMARKS.md)
- **Migration & compatibility**: [docs/aion/AION-MIGRATION-AND-COMPATIBILITY.md](docs/aion/AION-MIGRATION-AND-COMPATIBILITY.md)
- **Known limitations**: [docs/aion/AION-KNOWN-LIMITATIONS.md](docs/aion/AION-KNOWN-LIMITATIONS.md)

## Hard Invariants
- `engine/eidolith` and `engine/eidolith-horizon` MUST remain `#![forbid(unsafe_code)]`, zero external crates, Rust 2021 edition, MSRV `1.70+`, deterministic CPU reference execution.
- Preserve `src/aegis.rs` (runtime integrity), `src/genesis.rs` (WorldForge I terrain), and 100% of existing `v0.5.0`/`v0.4.0` C ABI layouts and legacy codecs.
- Keep Android 2D `libeidolith_ffi.a` free of 3D symbols (`HAS_3D_SYMBOLS=0`, built without `cosmogenesis-v4`) and 16 KiB ELF-aligned (`0x4000`).
- Never fabricate physical Pixel 10 Pro Fold FPS, commit secrets/keystores/local paths, or modify external/game repositories.

## Verification Commands
```sh
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release --no-default-features --features minimal-headless --test aion_nexus
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release --no-default-features --features renderer-only --test aion_nexus
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release --features vesperwake-adapter --test worldforge
cargo test --manifest-path engine/eidolith-horizon/Cargo.toml --locked --offline --release
cargo test --manifest-path engine/eidolith-ffi/Cargo.toml --locked --offline --release --features horizon-v2,cosmogenesis-v4
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_feature_cost_probe
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_benchmark_suite
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_genesis_trials
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example aion_system_wide_proof -- --soak-secs 1800 --cold-restores 20 --inject-faults
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example noosphere_grand_trials -- --soak-secs 600
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example noosphere_consumer_validation
cargo run --manifest-path engine/eidolith/Cargo.toml --release --example leviathan_benchmark_suite
```
