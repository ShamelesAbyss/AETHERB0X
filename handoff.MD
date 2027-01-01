> **First Light · v0.4.0 · build 5** · [PR #5](https://github.com/ShamelesAbyss/AETHERB0X/pull/5) carries the complete development checkpoint into the release branch. Read the [release notes](apps/aetherbox/RELEASE_NOTES_v0.4.0.md), [qualification record](apps/aetherbox/OMNIGENESIS.md) and [living chronicle](docs/first-light/CHRONICLE.md). The [signed release](https://github.com/ShamelesAbyss/AETHERB0X/releases/tag/v0.4.0) was verified after publication. Keep its original signing identity for the next release. The previous handoff follows.

# AETHERB0X handoff · v0.3.0 Living Worlds

## State at handoff

- Release version: **v0.3.0**, Android **build 4**, ARM64, Android API 26+ with
  Vulkan. Package ID unchanged: `com.shamelessabyss.aetherbox`.
- Engine unchanged: EIDOLITH **v0.8.0 ETHELIA**,
  `e35589df9d6f43b42ec987c7b088bde65bf0afd4`. Changes stay in the opt-in
  AETHERB0X app; the stock engine/native SDK was not changed.
- Last gameplay checkpoint before this version/documentation commit:
  `b1f214a5c4404749ac0ef018c373092364215d5c`. This contains the
  v0.2.1 regular Android world-creation fix. The signed APK and public
  verification status are recorded on the GitHub release page when published.
- [Player-facing release notes](apps/aetherbox/RELEASE_NOTES_v0.3.0.md)
  and [qualification ledger](apps/aetherbox/AETHERBOX_HANDOFF.md).

## Changes since v0.2.1

- Native directional Rain/Snow drag, rain/drying brush input, joined shore
  breakers and cascades, and non-destructive camera drag with Inspect.
- New close-up creature silhouettes and selected life-stage art, plus a
  Cinderwash hint when Cinder Shell placement is unsuitable. The borrowed AG
  bestiary subset did not change existing V020 movement or habitat rules.
- Guide Wildlife and Awaken Grove. A verified awakening changes the same
  living actor, charges 40 vegetation once and records an ABJ9 command.
- Paid house construction stages, damaged forts, and a short-lived harbor
  supply cue from actual arrivals. The ordinary map shows a real recent
  dispute, which disappears immediately upon an accepted Truce.
- Read-only Android map and individual portrait exports. Accepted SONORA
  effects mix over the live score without a second AudioTrack.

## Evidence and limits

- Host evidence includes deterministic terrain and replay cases, normal
  world creation routes, exact Life actions and cold continuation, and
  real Weather and diplomacy regressions. Software Vulkan verified the
  Crystal Grazer and Cinder Shell using actual game draw data. JVM audio
  tests used an accepted native event clip; no physical speaker run.
- A host-only 128×128, 10,000-creature run accounted for all identities
  and reproduced continued simulation after cold reopening. This is not
  mobile FPS evidence. Exact full-workspace test coverage is incomplete.
- Private tests covered closed-file replay after an early rollover for
  a paid grove awakening and a driven Flintskitter with active projectiles.
  A separate bounded proof crossed tick 4,096. None of this enables
  Android durability; active settlement-defender history and several civic
  histories remain unqualified. Existing world sizes/replay caps remain.
- AG drafts #3 and #4 were not merged wholesale. #3’s default ABD1
  rollout is absent. Only the verified art/projection subset of #4 was
  integrated; its alternate behavior and sanctuary fixture are absent.
- No next-phase changes were started for Astra as part of this release.
