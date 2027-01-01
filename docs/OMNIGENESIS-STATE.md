# AETHERB0X · Rise of Empires

## Release order and Phase Zero

First Light 0.4.0 build 5 is the published baseline. [Living History 0.5.0](../apps/aetherbox/RELEASE_NOTES_v0.5.0.md) was integrated through PR #8 as build 6. The [Rise of Empires candidate](../apps/aetherbox/RELEASE_NOTES_v0.6.0.md) at `faeaffe` passed the [independent audit](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53122262226) and was signed. Its tag and release were held before publication when Phase Zero superseded the earlier acceptance of slow restoration. Keep all three identities distinct.

Pursue authenticated fast restoration, repeated rollover, background storage and recovery without changing the results of old saves. Keep installation tests, exact continuation checks and real emulator evidence separate from physical measurements. The next major development milestone is Pandæmonium with Wonder.

## Pre-release engineering record · 2027-01-01 UTC

Start with [PR #10](https://github.com/ShamelesAbyss/AETHERB0X/pull/10) and the [player notes](../apps/aetherbox/RELEASE_NOTES_v0.6.0.md). The mainline baseline was `f811fa75f60a30e930664893d3c8299a721283c3`. Living History 0.5.0 build 6 was in development there. The published Android build remains First Light 0.4.0 code 5, tag target `cefec50717fcb167025de9c95b9efec8e8c12a44`. Keep that release and signing identity immutable.

The new branch integrates the existing Kinship, Routes, Lantern Years and Trade Winds work. PR #3 at `fb2a17a` has a bounded experimental durable codec that excludes active civic histories. PR #4 at `fc238e7` adds a separate sanctuary roster. Neither replaces the later mainline implementation. Preserve the existing ETHELIA population and life stages.

Android starts in WorldActivity, enters through JNI and the Rust host, then records founding and wildlife via landfall. The host passes the frontier and peace bits to World and Journal. World advances transport, work, diplomacy and realms independently of the view. ABJF replays those inputs. The Android and desktop views consume the same civic workers, campaigns and buildings. Keep old saves on their existing simulation paths.

The gallery in the root README is from Android 15 x86_64 with software Vulkan at `68c0846`, Watershed 9181, side 64, one tap on Play and a fixed camera. In that revision, the observation strip counts people immediately and reports Chronicle totals through the preceding tick. At `8f82dfb` these totals moved to the same tick.

At `a8f87bb`, the same Android start on a Windows host reached 1,425 residents and 56 live towns at tick 512. Seed 31415 supported four simultaneous civilian vessels. The separate controlled fleet test provisions 100 paid supply voyages between 200 deliberately placed harbors. Keep these measurements distinct. The D-drive evidence contains individual journals for mid-action replays and an untouched control beside a fork where a riverbank was lowered and flooded.

Prioritize safe long-history rollover and bounded cold-open latency before publication. The engine’s single Entropy surface supports 65,536 cells. Keep larger regional experiments separate. Run the emulator upgrade and wide-screen journey at the final source SHA before calling the candidate qualified.

## Historical milestones

Work on AETHERB0X in the private repository. Keep release work on reviewed, exact revisions and continue independent gameplay work in isolated branches. The owner removed the four-hour continuation. Resume here on interruption, without competing scheduled jobs. Check the live PRs and the latest release before relying on this snapshot.

The priority is autonomous settlement growth, visible work and government decisions in ordinary playable worlds. Preserve older journals, the production signing identity and the private repository. Use AETHERB0X, EIDOLITH and Shameless Abyss in player-facing material.

## Routes checkpoint · 2027-01-01 UTC

- Kinship #6 integrated at `eee51db`. The production build is still First Light 5. The loom-rc worktree holds [Living History #8](https://github.com/ShamelesAbyss/AETHERB0X/pull/8), build 6. [Check the emulator run](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53106237854) for a passing 5 to 6 upgrade and both screen layouts. The two clean local ARM64 builds at `63f5e67` matched with a fixed source location. Keep the separately signed preview isolated.
- Inspect the [read-only audit #7](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53106875948) before the [local controller #9](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53105743079). The release-audit worktree now holds `infra/release-bundle`. Rerun the player and engine checks on the final main commit before qualification. Production enrollment remains a separate one-time private step. Do not publish partial assets.
- The trail worktree holds `feature/cloth-atlas`. Android Routes and the native household query meet at `41ea737`. On the Android 15 x86_64 guest, Krag’s two branches opened Erik, and the loss at Cairnwatch opened Boric’s history. [Reproduce the comparison](../apps/aetherbox/docs/carried-customs.md) across all 53 stops. This is newer than the candidate. It is neither an ARM64 measurement nor a phone test.
- The household worktree branches from `feature/carried-customs` into `feature/trade-winds`. Next, investigate which exchanges connected previously isolated towns and what a failed connection might cost. Use evidence of actual deliveries and label hypothetical breaks clearly. Keep the player’s worlds unchanged.

## Earlier record

- [First Light v0.4.0](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.4.0) is the latest confirmed production release. Build 5, ARM64, tag target `cefec50717fcb167025de9c95b9efec8e8c12a44`. Keep its twelve assets intact. A development build carrying its version is never a production upgrade.
- The primary worktree holds [Kinship #6](https://github.com/ShamelesAbyss/AETHERB0X/pull/6). It records adoptive relationships at paid births. The household worktree added town histories, migration, deaths, vacancies and succession on `feature/household-memory` through `aa2eb97`. It now holds `feature/heirlooms` for a playable family weaving tour.
- The trail worktree combined `feature/family-trail` through `4f42aa7` and the household branch as `feature/chronicle-trails`. The integrated Android preview at `f6a5d16` passed the original save import, all-town timeline, two life stories, family follows, manual camera release and travel between towns. The follow marker in `8aafda9` distinguishes individual tiles with the same enamel palette used in the family register.
- The release-audit worktree holds `infra/local-release` after [read-only audit #7](https://github.com/ShamelesAbyss/AETHERB0X/pull/7). No signing keys in hosted CI. Before any production automation, the owner must enroll the existing certificate privately on a dedicated local signing identity. Retain the independent offline signer. Do not reuse another project's credentials or upload a production key.
- [Kinship qualification](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53103242429) and [audit qualification](https://github.com/ShamelesAbyss/AETHERB0X/actions/runs/53103608891) followed a disk failure on both earlier hosted guests. The revised emulator build reuses a preinstalled NDK. ARM64 remains pinned. A pull-request run alone cannot qualify a production release.

## Build 6 checkpoint

The release worktree holds `release/v0.5.0` with the integrated game at `23f39c3`, the proof from `d136aab` and version revision `63907e3`. The application and both Rust crates now identify as 0.5.0. Qualification rebuilds the previous production source for the x86_64 guest, checks upgrade from 5 to 6 with an ephemeral signing identity and requires the loom screenshot. Keep the newer release untagged until the exact main tree has passed all jobs, the independent audit and local signing.

The first pair of hosted retries cleared the storage barrier. Both saved worlds survived their upgrades. Both test drivers then missed the expected change during pinch. [Kinship](https://github.com/ShamelesAbyss/AETHERB0X/pull/6) now waits on the actual pixel difference. [Audit](https://github.com/ShamelesAbyss/AETHERB0X/pull/7) and the candidate also pace the finger motion. Inspect the newest runs and any failure footage before merging. Release tooling on `infra/local-release` needs integration after the read-only audit. A local rehearsal at `23f39c3` produced two matching ARM64 APKs when the clean source directories used the same absolute path. It is a build-5 development rehearsal only.

## Reproducible stories

[The chronicle](first-light/CHRONICLE.md) and [Kinship field notes](../apps/aetherbox/docs/kinship.md) document the two seed 9181 histories. Use the original 992-byte three-generation journal. Compare the concurrent milestones at ticks 679 and 680 to the world where expansion continued. Reopening and saving both original worlds produced identical journal bytes. Kinship records represent adoption, not biological inheritance. The log has a bounded history. An observed leadership vacancy alone does not reveal a cause of death.

Use the local workspace launcher for isolated compilation, packaging, native tests and footage on the secondary build drive. Keep machine paths outside this repository. Discard only known reproducible, retired outputs. Use dedicated emulators with an explicit serial, isolated ADB and throwaway certificates. Compare whole recordings with desktop offscreen Vulkan. Neither measures a physical phone. Do not use personal devices, external app hosting or uploads to ApkRunner.

## Beyond the first cloth

Follow a living branch after the death of a founder. Find a family whose members live across a sea route. Make a town remember where its traditions came from and how a refugee carried them, including the names and places that were lost. Preserve determinism through an explicit world-format boundary if a new custom changes simulation outcomes. Qualify longer-lived worlds against interruption, late history rollover and corrupt checkpoints before raising replay limits.
