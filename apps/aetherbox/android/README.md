# AETHERB0X Android host

The [First Light checkpoint](../OMNIGENESIS.md) covers ARM64 builds, test signing, the emulator-only x86_64 target and gameplay evidence. The default build remains compile-only. See [journey.sh](tests/journey.sh) for the disposable Linux guest and [run.ps1](tests/instrumentation/run.ps1) for the Windows driver.

This isolated host uses its own package `com.shamelessabyss.aetherbox`. Java hosts a
SurfaceView, accessible controls, and input; it never paints the world. JNI passes the
Surface's retained ANativeWindow to the unmodified EIDOLITH DirectVulkanRenderer.
Rust owns one seeded sandbox, the camera, tool/step commands, and the same procedural
studio atlas and styled frame source as the Linux host. Only the app-local Rust C ABI
uses unsafe pointer handling. A dedicated Android game HandlerThread owns the world and runs all Rust calls,
including cold save replay; the native renderer's
worker owns Vulkan and receives packet copies.

The stock renderer accepts 16 f32 values and one i32 flag per quad in separate arrays;
JNI submits the Rust frame via the 16,384-entry painter-ordered background stream with a single negative legacy
terrain ID. The stock terrain residency gate is satisfied by an unused 1×1 dummy
texture. Flag 2 samples the real procedural surveyor atlas. No stock engine target or
other app package is changed. The presentation indicator requires a current epoch and
generation with Vulkan queue acceptance; it is not panel scanout or FPS.

Hold **−** or choose **World → Fit whole map** to frame the board. Drag to
bring even a corner tile to the center. Pinch and slide together to keep the
same spot between your fingers until the camera reaches an edge. Lift either
finger to continue panning. Folding or rotating retains the camera's focus
and relative zoom within the new screen's limits.

Tap **Watch** or hold **World** for observation. The map powers fold away.
Double tap a village to focus, tap **Fit** to see the world again, and tap
once on the map to restore the tools. The time strip shows the current tick
and highlights the selected speed in amber. Tap **»** to cycle speeds, hold it to choose a speed,
or tap **1×** for normal time. **Play** and **Pause** work here too.
The display stays awake while the simulation runs in observation.
**World** contains save/load and new-world actions. **Menu** contains time
step, speed, sound, and the other world tools. Tap the top status for details.

The in-world Vulkan tools start folded away, leaving category tabs on the map.
Tap a category to open its drawer, and tap it again to reclaim the map area.
The tools, inspection, and pause state use the same WorldUi and journal routing
as the native app. The drawn HUD does not yet expose individual tab items to
Android accessibility. Recreated surfaces invalidate touch actions and
presentation proof. Backgrounding stops simulation and retries. Speed selects 0.5×/1×/2×/5×/20×
simulation cadence targets, not frame rates. A full step is always authoritative;
the worker never catches up after a delay and backs off when a tick is expensive.
Draw requests use a separate lifecycle-gated Choreographer callback. Playback
waits 33 ms between draws. Moving the camera requests the next available frame.
The shared AEGIS-budgeted
packet builder interpolates actual resident creature movement; it does not step
simulation from presentation callbacks.

New opens the six real generation presets and accepts an unsigned 64-bit seed.
Optional **10k Ecology Mode** starts a 96×96 world and requests at most 10,000
agents in the tick-zero canonical journal. Admitted rows depend on habitat and
the actual admitted count is shown. This mode is separate from the standard
Bestiary and cannot also spawn standard Bestiary individuals.
Creating a world starts a fresh unsaved session. The first Save allocates a
new UUID even when another world uses the same seed. Each manual Save stages
the current ABJ in the private directory, syncs and checks the bytes, then
publishes by atomic rename and verifies the result. A writer whose copy of
the previous journal has gone stale cannot overwrite the newer version.

Load shows up to 32 named slots and the original legacy checkpoint. After
confirmation, the native owner prepares a separate candidate and uploads its
atlas before replacing the live world. Subsequent saves update only the selected
slot. The original legacy file stays at its original path. Reading the shelf
leaves malformed files and recovery sidecars alone. Launch never selects a
previous world automatically.

The original vector launcher icon depicts a brass-framed teal world cube, with a
monochrome themed variant on Android 13+. It uses no external art. Sound starts
muted; the optional toggle plays only a single recent authoritative event as a bounded
360 ms 48 kHz stereo clip, capped to two clips per second. No soundtrack or choir
is synthesized by this host. The worker drops pending cues on mute/pause/world switch,
honors Android audio focus, and does not start playback from draw callbacks. Device
audio, live Fold rendering, and complete mobile accessibility remain unverified.
The build script does not sign or deliver anything. No mobile gameplay, installability,
or Fold validation is claimed.

From the repository root with installed Rust arm64 Android stdlib, JDK 21, Android SDK
35/Build Tools 35, NDK 27.2.12479018:

```sh
ANDROID_SDK_ROOT=/your/sdk JAVA_HOME=/your/jdk \
  bash apps/aetherbox/android/build-host.sh /tmp/aetherbox-android-host
```

Set `ANDROID_STATIC_PACKAGE_CHECK=1` to assemble and inspect an unsigned local
scratch package using AAPT2/zipalign (no Gradle wrapper or network required). This is
packaging validation only; it is neither a signed candidate nor distributed artifact.

`WorldSlotsTest.java` is a dependency-free JVM check for independent equal-seed
slots, reopening by exact identity, preserved legacy bytes, recovery visibility,
symlink and traversal rejection, unsigned seed bounds, and the slot cap.

More → Renderer & lifecycle shows app callback serials, native epoch/generation,
current accepted-present proof, cumulative queue accepts, Java pulse/frame requests,
logical ticks and manual gameplay receipts. Audio-service and PCM-queue results are
reported separately from actual playback; panel scanout, FPS, and production
performance stay explicitly unmeasured. More → Run separate rehearsal is an explicit
six-tick CPU/journal fixture. It pauses the current session, uses a newly created
temporary world, and compares cold replay bytes without writing saves or rendering
that fixture. This does not substitute for Android Vulkan/physical Fold testing.

### Explicit file exchange
More exports the actual top-down map (512×512 PNG), a selected standard Bestiary
creature's procedural portrait (128×128 PNG), or its exact 228-byte ETH1 card.
Inspect a tile with exactly one living standard creature before choosing
its portrait/card; the captured individual identity is never inferred from
the atlas artwork. PNGs are bounded to 2 MiB. ORACLE JSON reports only app
observations, marking playback, panel scanout, FPS, GPU/thermal and physical Fold
results `UNMEASURED`. It does not embed a world save or private filesystem paths.

To import, first inspect the destination tile, then choose **More → Import ETH1**
and confirm the displayed tile. Only an exact canonical 228-byte ETH1 record can
reach the journal; a changed world/inspection, malformed card, duplicate lineage,
or incompatible habitat/mode leaves the world untouched. The canonical importer
also rejects cards from the same seed as the destination world. Imported creatures can
be explicitly saved and reloaded as ABJ2; save selection still accepts legacy ABJ1.
No automatic save runs after import.

Every file passes through Android's Storage Access Framework with a user-chosen
document/destination and temporary URI access. There is no automatic path access,
upload, background sharing, or persisted provider permission. Activity/process
recreation invalidates the in-memory chooser ticket rather than replaying it.
Provider UI and file I/O on a physical Android device are not yet verified.

### Live world inspector
Choose the shared HUD's **Inspect** tool, then tap a world tile. Android opens a
selectable, scrollable read-only snapshot of that exact tile and logical tick.
It can show a standard creature or exotic's identity, life stage, health, energy
and expressed gait family, mass-colony actor stats, and co-located town and worker
details. Town reserves and workshop tier come from the simulation. The worker
section separates its actual job from the CORTEX-proposed intent, and labels the
latest typed environmental memory by incident, tile and tick. Terrain fields
remain available even when there are no inhabitants. When multiple same-class
inhabitants share a tile, inspection shows the lowest stable ID; this does not
loosen the separate exact-one-creature requirement for a portrait/card selection.

The inspector does not advance, observe by training, save, request audio, or
change the world. A stale Surface hit is not delivered. The build script checks
23 app JNI exports, including the bounded UTF-8 inspector and ambience bridges.

### Optional Specimen Studio
More → Specimen Studio prepares the actual 51 representative Ethelia archetypes
only when opened. The app keeps the 512×512 RGBA page immutable after the first
successful Rust bake and submits it through the stock LUMEN Scene atlas
(selector 4). Pose chooses deterministic Idle A/B and Walk A/B previews.
The Studio pauses the current world, blocks gameplay input and hides world
buttons until Back to world. No representative specimen is installed or
saved. Opening, changing pose and closing each request a fresh Vulkan epoch;
if no accepted present can prove the Studio after bounded retries, Android
stages a clean world-only renderer. It waits for the old SurfaceView lifecycle
to retire, verifies the same exact journal, and attaches the new renderer to a
new SurfaceView without replacing the paused World or save slot. Recovery only
claims presentation when a new Vulkan accepted-present is observed; the recovery
path is not yet tested on a physical device. Panel scanout is not claimed.

On a normal return from a Vulkan-proven Studio frame, the same renderer can
reuse its resident scene page for world houses, halls, and existing field
specimens. A missing proof, surface detachment, or fallback renderer leaves this
optional world art disabled; reopening the Studio can qualify it again. No
additional bake happens in the normal world frame path. The read-only tile
inspector reports authoritative field specimens already present in the slot.

### Living ambience preview
With Sound enabled, More → Preview living ambience requests one approximately
0.68-second audition based on the current world's observed inhabitants and
diplomacy. The world thread observes once; the focus-aware AetherAudio thread
synthesizes original stereo PCM from that value only. No world pointer crosses
into audio, no effect events are consumed, and redraws never schedule music.
Mute, app pause, view recreation, Studio entry, and world-storage transitions
discard pending audition playback. This is not a continuous soundtrack.

### World Chronicle and history CSV
More → World Chronicle shows the latest 24 actual game receipts in a selectable,
scrollable snapshot with world seed and tick. Reading it does not pause or advance
the simulation. More → Export history CSV captures those receipt rows as a separate
bounded CSV and writes only through the Android destination chooser. Neither is a
save or a telemetry/performance report.

The Chronicle also shows exactly how many replay-recordable ticks remain.
At the current finite replay boundary, Play and manual Step stop without
recording another tick. The same world remains available for inspection,
saving, and exports; other step failures are not reported as replay exhaustion.

### Live world score (opt in)
With Sound enabled, More → Start live world score streams the original EIDOLITH
choir score from the current world. The app updates its value-only musical
snapshot after game activity at most four times per second. Audio synthesis
runs in fixed 48 kHz stereo blocks on AetherAudio, not on frame callbacks.
The score replaces event sounds while selected. Stop it in More, or use Sound
Off; focus loss, app pause, surface transitions, Studio, and world switching
stop it without automatic restart. Device playback remains unverified.

### Local fast resume

A named local save still commits the regular ABJ file first and verifies it
by readback. A separate optional cache goes under the application's
no-backup directory. Its app-only AndroidKeyStore HMAC binds the exact
canonical slot UUID, the matching ABJ bytes and a bounded native payload.
No cache or authentication key can be imported or exported. Missing, invalid, interrupted, or stale caches fall back to the
original bounded ABJ replay. The journal action/tick ceiling is unchanged.

ABJ1 and ABJ2 retain their ABC1 frame and ACP1 payload. Frontier ABJF uses
ABC2. Its HMAC covers the header (including slot, journal digest and lengths)
and the SHA-256 digest of the complete AFP1 payload, up to 32 MiB. The game
checks the embedded ABJF and payload before accepting a candidate. A rejected
cache or unsupported state uses replay.
After successful replay the owner can replace the disposable cache if the
live journal still matches the slot byte for byte. Imports always validate
by replay and create a separate slot. The Frontier import can capture its
own replay result before disposing of the temporary world. Its journal
must round-trip byte for byte. Only after the fresh slot commits and reads
back correctly does the storage worker write an authenticated checkpoint
for that new UUID. This avoids a second replay on the first local load.
The current world and its own save slot are never replaced by an import.

Journal and cache writes run on a bounded storage worker separate from
document providers. Native capture and restore run on the world owner while
paused. A pause, surface change or newer realm before the final acceptance
ticket vetoes the candidate.

### Qualifying Frontier resume

In the Android gameplay and upgrade workflow, manually select
`checkpoint_journey` to run the independent checkpoint test. Default runs
still exercise the upgrade. On a fresh API 35 x86_64 emulator the driver
advances Watershed seed 9181 through eight single steps, saves, then performs
three cold loads. The first must use the checkpoint. The second changes one
byte of the private test tag and requires replay. The third must use the
repaired checkpoint. Two more launches create a private copy at tick 8,
save at ticks 10 and 42, check the export guard and reopen the private world
at tick 42. The portable journal stays untouched. Compare the six
screenshots and `checkpoint/checkpoint.json` for process IDs, journal digest,
full census and restore paths. Timings begin at Load confirmation and include
input and polling delay through status and Vulkan submission. They exclude
process startup and physical display latency.

For a native host comparison, set `AETHERBOX_FRONTIER_DEMO` to an existing
portable Frontier journal. From the repository root run the following check.

```sh
cargo test --manifest-path apps/aetherbox/android/rust/Cargo.toml --release --locked --offline \
  --lib frontier_checkpoint_abi::imported_frontier_checkpoint_benchmark -- --exact --ignored --nocapture
```

This measures replay, capture and two cached restores on the build host.
`shared_atlas` reuses the active world's immutable art for the same seed.
`cold_atlas` rebuilds it after every previous owner has closed. Both paths
must match four further ticks of uninterrupted play. These measurements
exclude Android storage, Keystore, JNI copies and rendering.

### Private worlds

Save a Frontier world, then choose **World → Private worlds → Create copy**.
This requires the live world to match its saved ABJF exactly. Copying leaves
the portable original on the Realm Shelf. Continue playing the private copy
and use **World → Save private world** to keep progress. To return after
closing the app, choose **World → Private worlds → Load private**.

**A private copy is tied to this installation.** It cannot be exported.
Clearing app storage, uninstalling, or losing the installation key can make
it unrecoverable. Keep a backup of the original portable world. Reopening
that original restores its earlier progress.

The private journal compacts the world into an immutable base and
retains at most 32 ticks or 256 actions in its suffix. A regular save sends
only the suffix across JNI while the generation is unchanged. The private
shelf maintains two independent copies of the base per slot as saves
alternate. The inactive side receives any required base first. A signed
record binds the slot, side, publication sequence, base length, SHA-256
digest and exact suffix. Renaming this record is the commit point. An
interrupted write leaves the other side available. Android checks both
versions and can recover the previous intact save. The app reports the
recovered tick. This is process interruption protection on private storage,
without a guarantee against hardware failure.

### World size
New world offers Standard 64 × 64, Expanded 96 × 96, and Wide 128 × 128.
Automatic retains the original 64 × 64 normal and 96 × 96 Ecology defaults.
Seed, preset and chosen size travel in the same ABJ envelope; older slots do
not change. Wider maps reach the existing replay budget sooner. The Chronicle
shows the exact ticks remaining for the live world.

### Portable world backups

In gameplay, choose **World → Export world backup…**, then pick a destination
in Android's document chooser. The `.abj` is a copy of the current native
journal at capture, including gameplay changes made since the last shelf
save. Export does not create or replace a Realm Shelf slot. A provider write
error may leave an incomplete document at the chosen destination; export
again if notified of a failure.

To bring a backup back, choose **World → Import world backup as new slot…**.
The app validates supported legacy and current ABJ journals by native replay,
then writes a separate Realm Shelf entry. Use **Load saved world** to open
that copy. The current world and existing slots are not overwritten. Larger
or older worlds may take longer to validate; private checkpoint data is not
accepted, and the existing replay limits still apply.

### Waterline brush (post-v0.2.1 development)

With **Brush drag** on, select **Rain** or **Dryspell** in Weather and drag
one finger to affect individual tiles along the stroke at the selected
**Force**. A single tap still uses the selected brush shape. A valid drag
affects at most 24 distinct tiles and applies on release. Pinching, a
surface change, or dragging into the power drawer cancels the pending
stroke. The result distinguishes tiles actually changed from accepted
commands recorded in the journal. No new save format is required.

### World creation bridge regression

Run `python3 apps/aetherbox/android/tests/test_jni_new_world.py` from the
repository root with a C++17 compiler. This compiles the production JNI
new-world entry with owner/renderer doubles. It checks that flagged regular
worlds and Three Hearths reach the Rust owner unchanged, and refuses invalid
requests and failed atlas uploads without replacing the active world. Rust
host tests exercise actual creation; this check is not an Android device run.

Both `android/build-host.sh` (before ARM64 compilation and package output)
and the app's `tools/qualify.sh` run the fail-closed host gate
`bash apps/aetherbox/android/tests/qualify_new_world.sh`. It requires
Python 3, a host C++17 compiler (`CXX`, default `c++`), and Cargo with
the locked offline dependencies present. The native host test creates all
six normal presets with the default V020 rules, using 64, 96 and 128 maps
and exercising Ecology on one case, then saves and reopens through the
production Rust owner and checks exact journal bytes. A zero-test run fails.

This is not a physical Android UI test. With device testing separately
authorized, use a disposable new world: launch the installed build, open
**World → New world**, leave defaults untouched and tap **Create**. Verify
the map appears, **Save world**, then **Load saved world** to verify the
checkpoint opens. Record the exact APK and device for that result; do
not infer it from host passes.
