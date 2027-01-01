# Operation Omnigenesis · Living History

## What to pick up next

Work on AETHERB0X in the private repository. Keep release work on reviewed, exact revisions and continue independent gameplay work in isolated branches. The owner removed the four-hour continuation. Resume here on interruption, without competing scheduled jobs. Check the live PRs and the latest release before relying on this snapshot.

The aim is a world worth visiting again. Let inhabitants carry individual stories into other settlements, let civilizations react to terrain and each other, and give the player meaningful ways to intervene. Use EIDOLITH, ETHELIA and PROMETHEUS for original procedural worlds, creatures, cultures, journeys and art. Preserve older journals, the production signing identity, the private repository and the AETHERB0X, EIDOLITH and Shameless Abyss branding.

## Current record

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
