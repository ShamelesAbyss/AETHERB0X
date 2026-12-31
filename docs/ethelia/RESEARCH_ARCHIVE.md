# Operation Ethelia — Research Archive & Licensing Firewall

**Evaluation Date:** 2026-12-30  
**License Policy:** Apache-2.0 compatible, zero external Rust crate dependencies, zero third-party models/textures/audio, pure safe Rust (`#![forbid(unsafe_code)]`).

---

## 1. Foundational Academic & Mathematical References

All implementations in `engine/eidolith-ethelia` are **original pure-Rust code** written from established public scientific and mathematical principles:

| Discipline | Primary Reference | Mathematical Principle Adapted |
| --- | --- | --- |
| **Virtual Creature Evolution** | Karl Sims, *"Evolving Virtual Creatures"*, SIGGRAPH 1994 | Separating genotype representation from expressed morphology, locomotion, and control |
| **Inverse Kinematics** | Aristidou & Lasenby (2011), *"FABRIK: A fast, iterative solver for the Inverse Kinematics problem"*, Graphical Models 73(5) | Forward-and-backward reaching chain solver reused from `eidolith-prometheus::anima` |
| **Central Pattern Generators** | Auke Jan Ijspeert (2008), *"Central pattern generators for locomotion control in animals and robots"*, Neural Networks 21(4) | Coupled oscillatory phase offsets driving biped, quadruped, hexapod tripod & octopod wave gaits |
| **Perceptual Color Science** | Björn Ottosson (2020), *"A perceptual color space for image processing (OKLab)"* | OKLCh ramp generation, cool-shadow/warm-light shifts, and perceptual palette quantization |
| **Reaction-Diffusion & Pattern Formation** | Alan Turing (1952), *"The Chemical Basis of Morphogenesis"*; John E. Pearson (1993), *Science 261* | Spot/stripe/vein morphogenesis (coupled with Prometheus Gray-Scott solver in `chroma.rs`) |
| **Collective Steering** | Craig W. Reynolds (1987), *"Flocks, herds and schools"*, SIGGRAPH 1987 | Local-rule swarm/school behavior at `Tier0ReflexSwarm` |
| **Standing-Wave Acoustics** | Ernst Chladni (1787), *Entdeckungen über die Theorie des Klanges* | Eigenmode nodal patterns $\sin(n\pi u)\sin(m\pi v) - \sin(m\pi u)\sin(n\pi v)$ on `AstralXenomorph` shells |
| **Emergent Synchronization** | Yoshiki Kuramoto (1975), *Lecture Notes in Physics 39* | Trust-weighted coupled phase oscillators driving Demo H's Symbiotic Resonance Halo & choir |
| **Ecological Dynamics** | C. S. Holling (1959); Lotka (1925) / Volterra (1926) | Bounded Type-II functional response preventing unrealistic instant extinctions |
| **Lossless Image Compression** | RFC 1951 (DEFLATE Fixed Huffman) & RFC 1950 (zlib) | Clean-room pure-Rust LZ77 + Fixed Huffman PNG encoder (`png_fast.rs`) |

---

## 2. External Repository IP & Licensing Firewall (Inherited from Prometheus)

Operation Ethelia strictly enforces the licensing guardrails established in [docs/prometheus/RESEARCH_ARCHIVE.md](../prometheus/RESEARCH_ARCHIVE.md):

| Excluded External Reference | License | Reason Rejected |
| --- | --- | --- |
| `ahujasid/mcp-for-blender` | **GPL-3.0** | Copyleft incompatible with Apache-2.0 EIDOLITH distribution; native MORPHOS/ICONOGRAPH used instead |
| `espeak-ng` | **GPL-3.0** | Copyleft; native pure-Rust dual-formant + modal vocal tract used instead |
| `Tencent-Hunyuan/HY-Motion-1.0` | **Custom Non-OSI** | Expressly excludes EU, UK, and South Korea; native CPG + 2-bone IK + FABRIK used instead |
| Heavy ML model weights (`TRELLIS`, `ACE-Step`, `Kokoro-82M`) | MIT / Apache-2.0 | Excluded from runtime/crate to preserve zero-dep determinism, small footprint, and CPU reproducibility |

**Audit Outcome:** `engine/eidolith-ethelia` contains **0 external Rust crates**, **0 copied external source files**, **0 third-party artwork/audio files**, and **0 ML weight blobs**.
