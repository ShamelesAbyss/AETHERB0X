# AETHERB0X · Wild Tides handoff

**Paused by the owner.** Development and the recurring job stay paused until the owner explicitly resumes them. This document records the release, without starting another milestone.

## Published baseline

| Item | Verified value |
| --- | --- |
| Android | v0.10.0 · version code 11 · ARM64 only · Vulkan · API 26+ |
| Release commit | `1e3ff5e615a21d547e0596ddf3819e500d319caf` |
| Application ID | `com.shamelessabyss.aetherbox` |
| Release | `v0.10.0` · GitHub ID 507091519 · [player notes](apps/aetherbox/RELEASE_NOTES_v0.10.0.md) |
| Production APK SHA-256 | `ad19204c1f2f4cb04d853174cbf3121a99998b14d0bf14d693c848b12beded7e` |
| First Light certificate SHA-256 | `9ee383c63fb2899c3a729d010e4c3fc52e844f572e655a4c276198e74d91f077` |

The release SHA identifies the exact source of the signed build. This handoff is a separate documentation commit after publication. Use `git log -1 --format=%H -- HANDOFF.md` for the documentation revision. Preserve existing tags, releases, backups, signed artifacts and private saves.

## What changed

- The opening atlas draws from six inhabited geographies. Compare restores up to six other recent charts with the same seed, terrain, size and founding rules. A pending seed blocks Create. Display changes retain the edit. Browsing history lasts until the atlas closes.
- Field notes rotate across the wildlife population. The Ecology legend combines species, habitat and energy filters. Inspectors show food, exits, nearby threats, previous position and a possible refuge. Shared tiles list two or three occupants. An exact watch stays attached to its original animal.
- The renderer separates nearby animals and adds distinctive stags, fawns, shoals and Gloom Stalker lineages. Terrain edges and settlement paving vary with the landscape. Harbor reports distinguish cargo aboard, returns and confirmed deliveries. Empty town sites have their own labels.
- Kingdom independence, heraldry, diplomacy, campaigns, trade, families, historical journals and existing private checkpoint behavior carry forward. Playback controls, notices and the atlas adapt to narrower and resized displays.
- The upgrade journey now exercises the original Dominion writer, Worldforge, then Wild Tides. The release controller checks the active public project ID, visibility, branch and revision. It remains isolated from production credentials.

## Verification at the release revision

- [Android checks](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53224703495) and [engine checks](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53224681634) passed. Hosted Android 15 used x86_64, SwiftShader and a disposable QA certificate. The compiled ARM64 production APK passed static identity, signature, alignment and payload checks. Physical installation and physical Fold performance remain unmeasured.
- Three Hearths at tick 28, Watershed 584 at tick 8 and Shattered Seas 9182 at tick 8 preserved their journals. Both 20-field censuses matched. The portrait high-seed journey reopened at tick 19 on a wide display. The second Android recording is a separate emulator run. The desktop film is Windows Vulkan.
- The 13 demonstration saves matched 195 sampled states in host replay. The offline field guide was checked at six viewport sizes. Two clean ARM64 builds agreed. The original certificate matched. All 12 release assets were downloaded and verified independently.
- [Qualification](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53226213592) · [published audit](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53226676769) · [latest audit](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53226837194). Retain the public qualification report, gallery and checksums with the release.

## Limits and unresolved work

Portable journals have a finite budget of 8,192 commands and 262,176 bytes. At sides 64, 96, 128 and 256 the respective tick limits are 65,536, 58,254, 32,768 and 8,192. Large or old worlds can take minutes to restore. Private copies are local and cannot be exported. Clearing storage or uninstalling loses private progress. Avoid destructive migration tests. Use copies of portable fixtures and disposable emulator state.

An engine test at `engine/eidolith/tests/aion_atlas.rs` failed once in PR #39 after a fixed 10 ms wait for stale-job accounting. The retry passed without edits. Investigate scheduling with a deterministic completion signal before changing assertions. The original pending-seed failure was resolved in #37. Physical battery drain, sustained heat, peak memory, late-world pacing and fold transitions still need measurement.

One hosted PR #39 run expected Shattered Seas after tapping the horizontal card rail, but the recorded preview already showed Wandering Continents before creation. The save check rejected the wrong test geography. Both upgrade stages had passed. A future test should verify the highlighted card after scrolling and before entering a seed. On a narrow screen, scroll the desired card fully into view and check the preview before tapping Create.

### Worldforge backlog for a future authorized session

1. Start with matched seeds and the [Worldforge surveys](apps/aetherbox/docs/worldforge/README.md). Measure coastline similarity, elevation, river continuity, mineral distribution, climate gradients and founding distance across sizes. Improve repetitive cases with measured examples. Evaluate terrain controls such as sea level without changing old seed interpretation.
2. Compare food, carrying capacity, settlement locations, species mix, naming and population divergence over generations on productive, arid, volcanic and island maps. Distinguish occupied towns from historical sites. Keep independent kingdoms, military campaigns, borders, colonization and naval supply observable.
3. Run paired untouched and disturbed worlds. Deplete a fishery, cut off water or clear a forest. Track migration, reproduction, mortality, regional extinction and recovery from a real source. Compare watched, unattended, zoomed and reopened timelines byte for byte. Keep legacy ecology as a separate compatibility case.
4. Profile cold restoration and rolling checkpoints before raising world or population budgets. Validate corrupt-checkpoint fallback and replay equivalence. Audit remaining legacy sprites, camera readability, UI insets, procedural flora, mountain relief and water motion on actual gameplay captures. Retain Pandæmonium and Wonder discovery goals without inventing unimplemented player claims.

## Branches and continuity

The [earlier First Light handoff](FIRST_LIGHT_HANDOFF.md) is preserved verbatim under its historical title.

`main` includes #37 (atlas and harbor work), #38 (Wild Tides) and #39 (public release validation). Their source branches are `world/archivist`, `world/wild11` and `world/open11`. No release changes remain pending on them. The handoff follows the release tag.

Open pull requests at handoff time were #4, #3. Remote-tracking branches outside the release ancestry were `origin/ag/aetherbox-durable-worlds`, `origin/ag/aetherbox-living-bestiary`, `origin/living-history-v050`.

Local branches outside the release ancestry were `feature/growing-cities`, `release/living-history`, `world/dominion-cache`, `world/dominion-crops`, `world/dominion-hinterland`, `world/dominion-names`, `world/field-notes`, `world/folio`, `world/ridges`, `world/safe-forge-test`, `world/tidegate`, `world/upgrade10`, `world/watchworks`. These branches and any older work in progress remain in place.

Keep other worktrees intact. Divergent historical refs can contain earlier implementations or individually integrated patches. Before reusing one, inspect `git worktree list`, `git status --short --branch`, `git branch -a --no-merged origin/main` and `git log --cherry-pick --right-only --oneline origin/main...BRANCH`. Never merge an old branch wholesale just because a ref survives.

## Reproduce and qualify

1. Fetch main and the exact release tag into a clean project worktree. Verify the peeled tag SHA above. Keep separate build, Cargo target, temp, evidence and packaging directories on the project-specific D: volume. Avoid global environment changes. Preserve historical fixtures and owner-only files outside Git.
2. From the repository root run `cargo test --locked --offline --release --manifest-path apps/aetherbox/Cargo.toml` and `cargo test --locked --offline --release --manifest-path apps/aetherbox/android/rust/Cargo.toml --lib -- --test-threads=1`. For map fixtures set `AETHERBOX_MAP_TEST_OUTPUT` to a fresh scratch folder. Run `python -B -m unittest discover -s apps/aetherbox/tools -p "test_release_*.py"`. Use the pinned toolchains and Java checks in the [Android workflow](.github/workflows/aetherbox-journey.yml).
3. For unsigned ARM64 builds use PowerShell 7.4+, JDK 21, SDK 35, Build Tools 35.0.0, NDK 27.2.12479018 and the Rust aarch64-linux-android target. Run `./apps/aetherbox/android/build-arm64.ps1 -Out <fresh-output> -Sdk <sdk-root>` under a non-signing account. The official pair uses two clean archives at the same extraction path with independent output and scratch folders. Different paths can change native code generation.
4. For any future authorized release, review the exact main SHA, engine run and manually dispatched Android journey. Check the previous public release and every save receipt. Follow the [controller](apps/aetherbox/docs/release-controller.md) and [audit](apps/aetherbox/docs/release-audit.md) procedures. Keep production signing local in the owner's interactive terminal. Never collect a password in chat, scripts, logs, CI or environment variables. No preview keys. Confirm unchanged payload, v2/v3 signatures, 16 KiB alignment, ARM64 identity, certificate continuity and SHA-256.
5. Keep downloads exclusively in GitHub Releases and release notes. Verify the tagged source and all assets independently before declaring success. Keep public material game-focused. Use a project development commit identity. Never rewrite published history. Only disposable emulators and authorized hosted runners may use ADB. No personal Android device or external APK uploads.

## Continuation prompt

> I explicitly authorize resuming AETHERB0X development. Read HANDOFF.md, check the live public main branch, latest release, open PRs, Actions and local worktrees, and preserve unfinished work. Begin with reproducible restoration and ecology comparisons on the documented Wild Tides seeds. Preserve save and signing compatibility, independent civilizations, Dominion, Worldforge, Pandæmonium and Wonder. Use isolated project build storage and approved emulators. Keep recurring automation paused unless I separately request reactivation. Do not change release history or use my phone. Report measured results and remaining limitations.

AETHERB0X · EIDOLITH · Shameless Abyss
