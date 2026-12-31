# AETHERB0X Android host (opt-in, compile only)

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

Java supports accessible Play/Step/Fit shortcuts, drag-to-pan, pinch-to-zoom,
and tap conversion into the shared Rust Vulkan HUD. Its tabs, inspection, command
receipts, and pause state use the same WorldUi and journal routing as the native app.
The drawn HUD does not yet expose individual tab items to Android accessibility. Recreated surfaces invalidate touch actions and
presentation proof. Backgrounding stops simulation and retries. Speed selects 0.5×/1×/2×/5×/20×
simulation cadence targets, not frame rates. A full step is always authoritative;
the worker never catches up after a delay and backs off when a tick is expensive.

New opens the six real generation presets and accepts an unsigned 64-bit seed.
Optional **10k Ecology Mode** starts a 96×96 world and requests at most 10,000
agents in the tick-zero canonical journal. Admitted rows depend on habitat and
the actual admitted count is shown. This mode is separate from the standard
Bestiary and cannot also spawn standard Bestiary individuals.
Creating a world starts a fresh unsaved session without writing or replacing any
checkpoint. Save verifies bounded canonical ABJ1 bytes and performs a readback after
AtomicFile commit. The first Save allocates a separate UUID slot; repeating a seed
does not reuse an old world's file. Load shows the private Realm Shelf (up to 32 UUID
slots plus the original legacy checkpoint), explicitly confirms switching, then
replays into a fresh Rust candidate and prepares its atlas before swapping the live
world. The selected checkpoint is the only one subsequent Saves can update. The
original legacy file stays at its original path and is never selected by New.
Malformed files and recovery sidecars are not automatically removed, adopted, or
replaced. There are no automatic writes, reads that repair sidecars, destructive
slot operations, Android save exports, or automatic restore on process restart.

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
