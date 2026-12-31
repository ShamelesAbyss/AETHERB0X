# AGENTS.md — EIDOLITH Handoff Guide

- **Current release**: `v0.8.0 — ETHELIA` (The Infinite Bestiary; official unified `0.8.0` across all 6 crates, preserving `nexus.rs` C ABI minor `6`)
- **Release notes & handoff**: [docs/release-v0.8.0.md](docs/release-v0.8.0.md) · [ETHELIA_V080_RELEASE_HANDOFF.md](ETHELIA_V080_RELEASE_HANDOFF.md)
- **Canonical ledger**: [docs/aion/AION-ACCEPTANCE-LEDGER.md](docs/aion/AION-ACCEPTANCE-LEDGER.md)
- **Ethelia docs**: [docs/ethelia/README.md](docs/ethelia/README.md) · [docs/ethelia/ARCHITECTURE_AND_ENGINE_AUDIT.md](docs/ethelia/ARCHITECTURE_AND_ENGINE_AUDIT.md) · [docs/ethelia/MATHEMATICAL_SPECIFICATION.md](docs/ethelia/MATHEMATICAL_SPECIFICATION.md) · [docs/ethelia/DIVERSITY_AND_BENCHMARKS.md](docs/ethelia/DIVERSITY_AND_BENCHMARKS.md) · [docs/ethelia/VISUAL_GALLERY.md](docs/ethelia/VISUAL_GALLERY.md) · [docs/ethelia/DOWNSTREAM_INTEGRATION_GUIDE.md](docs/ethelia/DOWNSTREAM_INTEGRATION_GUIDE.md)
- **Prometheus docs**: [PROMETHEUS_ASTRA_INTEGRATION_HANDOFF.md](PROMETHEUS_ASTRA_INTEGRATION_HANDOFF.md) · [docs/release-v0.7.0.md](docs/release-v0.7.0.md) · [docs/prometheus/BENCHMARKS_V070.md](docs/prometheus/BENCHMARKS_V070.md) · [docs/prometheus/DOWNSTREAM_ADOPTION_GUIDE.md](docs/prometheus/DOWNSTREAM_ADOPTION_GUIDE.md) · [docs/prometheus/RESEARCH_ARCHIVE.md](docs/prometheus/RESEARCH_ARCHIVE.md) · [docs/prometheus/EDEN_HANDOFF.md](docs/prometheus/EDEN_HANDOFF.md)
- **Architecture & feature matrix**: [docs/aion/AION-ARCHITECTURE-AND-FEATURE-MATRIX.md](docs/aion/AION-ARCHITECTURE-AND-FEATURE-MATRIX.md)
- **API reference**: [docs/aion/AION-API-REFERENCE.md](docs/aion/AION-API-REFERENCE.md)
- **Benchmarks & soaks**: [docs/aion/AION-BENCHMARKS.md](docs/aion/AION-BENCHMARKS.md)
- **Migration & compatibility**: [docs/aion/AION-MIGRATION-AND-COMPATIBILITY.md](docs/aion/AION-MIGRATION-AND-COMPATIBILITY.md)
- **Known limitations**: [docs/aion/AION-KNOWN-LIMITATIONS.md](docs/aion/AION-KNOWN-LIMITATIONS.md)

## Hard Invariants
- `engine/eidolith`, `engine/eidolith-horizon`, `engine/eidolith-prometheus`, and `engine/eidolith-ethelia` MUST remain `#![forbid(unsafe_code)]`, zero external crates, Rust 2021 edition, MSRV `1.70+`, deterministic CPU reference execution.
- Preserve `src/aegis.rs` (runtime integrity), `src/genesis.rs` (WorldForge I terrain), and 100% of existing `v0.6.0`/`v0.5.0`/`v0.4.0` C ABI layouts and legacy codecs.
- Keep Android 2D `libeidolith_ffi.a` free of 3D, Prometheus, and Ethelia symbols (`HAS_3D_SYMBOLS=0`, `HAS_PROMETHEUS_SYMBOLS=0`, `HAS_ETHELIA_SYMBOLS=0`) and 16 KiB ELF-aligned (`0x4000`).
- Never fabricate physical Pixel 10 Pro Fold FPS, commit secrets/keystores/local paths, or modify external/game repositories.

## Verification Commands
```sh
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release --no-default-features --features minimal-headless --test aion_nexus
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release --no-default-features --features renderer-only --test aion_nexus
cargo test --manifest-path engine/eidolith/Cargo.toml --locked --offline --release --features vesperwake-adapter --test worldforge
cargo test --manifest-path engine/eidolith-horizon/Cargo.toml --locked --offline --release
cargo test --manifest-path engine/eidolith-ffi/Cargo.toml --locked --offline --release --features horizon-v2,cosmogenesis-v4
cargo clippy --manifest-path engine/eidolith-prometheus/Cargo.toml --locked --offline --all-targets -- -D warnings
cargo test --manifest-path engine/eidolith-prometheus/Cargo.toml --locked --offline --release
cargo run --manifest-path engine/eidolith-prometheus/Cargo.toml --locked --offline --release --example demo_e_reconstruction_test
cargo clippy --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --all-targets -- -D warnings
cargo test --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --release
cargo run --manifest-path engine/eidolith-ethelia/Cargo.toml --locked --offline --release --example demo_reconstruct_ethelia
```
