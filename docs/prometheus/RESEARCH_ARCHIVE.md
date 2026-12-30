# Operation Prometheus — Research Archive

**Evaluated against:** `EIDOLITH v0.6.0 — AION` (`2fd856309ec4ab59da8cbd4d62896404790d1c62`, Apache-2.0, pure safe Rust `#![forbid(unsafe_code)]`, zero external Rust crate dependencies, MSRV 1.70+)  
**Preserved original branch:** [`feat/operation-prometheus`](https://github.com/ShamelesAbyss/EIDOLITH/tree/feat/operation-prometheus) (`6bb1438`)  
**Evaluation Date:** 2026-12-30

Every shortened URL (`t.co/*`) was resolved to its real destination via HTTP `Location` headers and verified against the GitHub REST API. All commit SHAs, dates, star counts, and license identifiers below reflect primary-source metadata retrieved directly during this operation.

---

## Summary Matrix

| # | Original Link | Verified Repository | Evaluated Commit (Date) | License | Strategy Verdict | EIDOLITH Target |
| --- | --- | --- | --- | --- | --- | --- |
| 01 | `https://t.co/ERFZPAay8Y` | `Donchitos/Claude-Code-Game-Studios` | `abc0de79d6ce` (2026-11-09) | **MIT** | Study Only | DAEDALUS workflow patterns |
| 02 | `https://github.com/gamedev-skills` | `gamedev-skills/awesome-gamedev-agent-skills` | `07bce98d05ba` (2026-12-27) | **Apache-2.0** | Study Only | ARGUS playtest loop |
| 03 | `https://t.co/6sf1AXLQkF` | `CoplayDev/unity-mcp` | `bfc882ade43e` (2026-12-30) | **MIT** | Study Only | DAEDALUS inspection schema |
| 04 | `https://t.co/N5DaFWgHkk` | `ChiR24/Unreal_mcp` | `e2cef09126bf` (2026-12-30) | **MIT** | Study Only | DAEDALUS material/scene contract |
| 05 | `https://t.co/5GH2W0h6Nf` | `genex-games/genex-desktop` | `26d6e8d9a924` (2026-12-30) | **MIT** | Study Only | ARGUS visual verification |
| 06 | `https://github.com/ahujasid/mcp-for-blender` | `ahujasid/mcp-for-blender` | `b4b723bbe1f2` (2026-12-29) | **GPL-3.0** | **IP Firewall / Reject Inclusion** | Build native MORPHOS + ICONOGRAPH |
| 07 | `https://t.co/OBCFaOXHyb` | `microsoft/TRELLIS` & `microsoft/TRELLIS.2` | `193e0502b5cb` (2026-10-27) / `75fbf0183001` (2026-06-05) | **MIT** | Adapt Math Only | MORPHOS deterministic SDF/voxels |
| 08 | `https://t.co/vWih7xB1hT` | `VAST-AI-Research/UniRig` | `6793c6640ff0` (2026-06-04) | **MIT** | Adapt Concept | ANIMA procedural rig trees |
| 09 | `https://t.co/02DpHf5adI` | `Tencent-Hunyuan/HY-Motion-1.0` | `c71ea6c694d8` (2026-11-13) | **Custom Non-OSI** | **Reject Incorporation** | ANIMA analytical IK + foot pinning |
| 10 | `https://github.com/jaisurya-dev-art/rigby2d` | `jaisurya-dev-art/rigby2d` | `60bbd6a07085` (2026-12-28) | **Apache-2.0** | Reference / Future Bridge | ANIMA / Atelier atlas + sockets |
| 11 | `https://github.com/RodZill4/material-maker` | `RodZill4/material-maker` | `bc8ed144edba` (2026-12-24) | **MIT** | Adapt Math Only | CHROMA pure-Rust material engine |
| 12 | `https://t.co/jaxfQ1Yycf` | `ACE-Music/ACE-Step` & `ACE-Step-1.5` | `2571b814cadf` / `2e59c9d00d62` (2026-12-14) | **Apache-2.0 / MIT** | Offline Ref Only | SONORA deterministic motifs |
| 13 | `https://github.com/chr15m/jsfxr` | `chr15m/jsfxr` | `b7b6aa27d62f` (2026-05-05) | **Unlicense** | Adapt Math | SONORA procedural SFX synth |
| 14 | `https://github.com/hexgrad/kokoro` | `hexgrad/kokoro` (`Kokoro-82M`) | `dfb907a02bba` (2025-08-06) | **Apache-2.0** | Optional Offline Tool | SONORA formant vocal synth |

---

## Detailed Evaluations

### 01 — `Donchitos/Claude-Code-Game-Studios`
- **Source:** `https://t.co/ERFZPAay8Y` → `https://github.com/Donchitos/Claude-Code-Game-Studios` (`abc0de79d6ce`, `main`, 2026-11-09, MIT)
- **Capabilities:** 49 specialized AI agent roles, 75 workflow skills, and studio-hierarchy coordination templates.
- **Decision:** **Study Only.** Keep EIDOLITH workflows lightweight and evidence-driven; no code imported.

### 02 — `gamedev-skills/awesome-gamedev-agent-skills`
- **Source:** `https://github.com/gamedev-skills` → `https://github.com/gamedev-skills/awesome-gamedev-agent-skills` (`07bce98d05ba`, `main`, 2026-12-27, Apache-2.0)
- **Capabilities:** 82 engine-aware game-dev skills and a playtest-refinement loop router.
- **Decision:** **Study Only.** Conceptually informs `ARGUS` automated visual/simulation QA; no code imported.

### 03 — `CoplayDev/unity-mcp`
- **Source:** `https://t.co/6sf1AXLQkF` → `https://github.com/CoplayDev/unity-mcp` (`bfc882ade43e`, `beta`, 2026-12-30, MIT)
- **Capabilities:** MCP bridge for Unity Editor scene/component inspection and asset automation.
- **Decision:** **Study Only.** Informs `DAEDALUS` typed JSON asset specifications; no code imported.

### 04 — `ChiR24/Unreal_mcp` (EngineWire)
- **Source:** `https://t.co/N5DaFWgHkk` → `https://github.com/ChiR24/Unreal_mcp` (`e2cef09126bf`, `dev`, 2026-12-30, MIT)
- **Capabilities:** MCP server + Unreal Editor plugin covering levels, Blueprints, UI, materials, and effects.
- **Decision:** **Study Only.** Separates inspection contracts from mutation commands; no UE5 dependency.

### 05 — `genex-games/genex-desktop`
- **Source:** `https://t.co/5GH2W0h6Nf` → `https://github.com/genex-games/genex-desktop` (`26d6e8d9a924`, `dev`, 2026-12-30, MIT)
- **Capabilities:** Open-source desktop app for AI-assisted build-and-play across engines.
- **Decision:** **Study Only.** No Electron/TypeScript runtime added; QA stays native in Rust.

### 06 — `ahujasid/mcp-for-blender`
- **Source:** `https://github.com/ahujasid/mcp-for-blender` (`b4b723bbe1f2`, `main`, 2026-12-29, **GPL-3.0**)
- **IP & Licensing Firewall:** **GPL-3.0 copyleft is incompatible with direct incorporation into Apache-2.0 EIDOLITH source or SDKs.** Requires an external Blender binary.
- **Decision:** **Reject inclusion; zero code copied.** Operation Prometheus builds an original pure-Rust headless 3D→2D baking pipeline (**MORPHOS + ICONOGRAPH**).

### 07 — `microsoft/TRELLIS` & `microsoft/TRELLIS.2`
- **Source:** `https://t.co/OBCFaOXHyb` → `https://github.com/microsoft/TRELLIS` (`193e0502b5cb`, 2026-10-27) & `TRELLIS.2` (`75fbf0183001`, 2026-06-05), **MIT**
- **Principles Studied:** Structured 3D Latents (SLAT) and sparse **O-Voxel** representations encoding coupled PBR surface attributes.
- **Decision:** **Adapt mathematical representation only.** Zero 4B-parameter ML inference; `MORPHOS` + `ICONOGRAPH` are 100% deterministic, training-free CPU Rust.

### 08 — `VAST-AI-Research/UniRig`
- **Source:** `https://t.co/vWih7xB1hT` → `https://github.com/VAST-AI-Research/UniRig` (`6793c6640ff0`, `main`, 2026-06-04, **MIT**, SIGGRAPH 2025)
- **Principles Studied:** Unified skeleton-tree hierarchies and proximity skinning concepts across diverse non-humanoid shapes.
- **Decision:** **Adapt concept, build natively.** Deterministic anatomical skeletons, analytical 2-bone IK, FABRIK, and foot pinning in `ANIMA`.

### 09 — `Tencent-Hunyuan/HY-Motion-1.0`
- **Source:** `https://t.co/02DpHf5adI` → `https://github.com/Tencent-Hunyuan/HY-Motion-1.0` (`c71ea6c694d8`, `master`, 2026-11-13, **Custom Non-OSI Community License**)
- **Critical License Discovery:** `License.txt` expressly states:
  > *"THIS LICENSE AGREEMENT DOES NOT APPLY IN THE EUROPEAN UNION, UNITED KINGDOM AND SOUTH KOREA AND IS EXPRESSLY LIMITED TO THE TERRITORY, AS DEFINED BELOW."*
  Also imposes Model Derivative/Output and Acceptable Use restrictions incompatible with Apache-2.0 global distribution.
- **Decision:** **REJECT incorporation and model usage.** Build original multi-anatomy procedural locomotion in `ANIMA`.

### 10 — `jaisurya-dev-art/rigby2d`
- **Source:** `https://github.com/jaisurya-dev-art/rigby2d` (`60bbd6a07085`, `develop`, 2026-12-28, **Apache-2.0**)
- **Capabilities:** Open-source 2D skeletal animation editor with mesh deformation, IK, physics, JSON/`.skel` export, and Rust runtime.
- **Decision:** **Compatible reference.** Design benchmark for `ANIMA`/`ICONOGRAPH` JSON manifests and logical pixel sockets.

### 11 — `RodZill4/material-maker`
- **Source:** `https://github.com/RodZill4/material-maker` (`bc8ed144edba`, `master`, 2026-12-24, **MIT**)
- **Capabilities:** Node-based procedural PBR material graphs (fractal/Worley noise, domain warp, SDF, normal/height/roughness derivation).
- **Decision:** **Adapt mathematical principles natively.** Built pure-Rust `CHROMA` adding Gray-Scott reaction-diffusion and coupled modal acoustic properties.

### 12 — `ACE-Music/ACE-Step` & `ACE-Music/ACE-Step-1.5`
- **Source:** `https://t.co/jaxfQ1Yycf` → `https://github.com/ACE-Music/ACE-Step` (`2571b814cadf`, Apache-2.0) & `ACE-Step-1.5` (`2e59c9d00d62`, MIT), 2026-12-14
- **Risk Assessment:** Large pretrained music weights introduce heavy storage/VRAM footprints and separate training-data provenance concerns.
- **Decision:** **Offline reference only; not adopted.** `SONORA` synthesizes 100% original procedural music motifs and physical audio natively in Rust.

### 13 — `chr15m/jsfxr`
- **Source:** `https://github.com/chr15m/jsfxr` (`b7b6aa27d62f`, `master`, 2026-05-05, **Unlicense**)
- **Capabilities:** Compact mathematical SFX synthesis (oscillators, frequency slide, vibrato, ADSR, LP/HP filters).
- **Decision:** **Adapt math natively.** Combined with a 5-mode physical modal resonance bank in `SONORA`, reusing `eidolith::resonance_acoustics`.

### 14 — `hexgrad/kokoro` (`Kokoro-82M`)
- **Source:** `https://github.com/hexgrad/kokoro` (`dfb907a02bba`, `main`, 2025-08-06, **Apache-2.0**)
- **Dependency Note:** Offline Python pipeline commonly invokes `espeak-ng` (GPL-3.0) — must never be bundled into Apache-2.0 runtime binaries.
- **Decision:** **Optional offline dialogue reference only.** `SONORA` implements an original zero-weight dual-formant vocal tract synthesizer in pure Rust.

---

## Independent Licensing Guardrails Enforced
1. **Zero GPL-3.0 code or assets** (`mcp-for-blender`, `espeak-ng`) enter EIDOLITH source, build graphs, or outputs.
2. **Zero territorially restricted / non-OSI models** (`HY-Motion-1.0`) enter EIDOLITH workflows.
3. **Zero external Rust crates, zero third-party models, zero third-party artwork, and 100% original procedural audio** inside `engine/eidolith-prometheus`.
