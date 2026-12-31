# AETHERB0X offscreen LUMEN proof
This opt-in C++17 CLI consumes the application's ABQ1 packets and draws against pinned
EIDOLITH LUMEN vertex and fragment SPIR-V. It never builds or links a second simulation,
does not create a window or swapchain in its offscreen mode, and cannot establish panel output.
The target is RGBA8 UNORM with alpha blending, identity orientation and zero time/quality.
The four shader descriptors are valid dummy textures because stage-one packets are solid
(flags=0). The output is a transfer readback in PPM (RGB). Unlike a CPU screenshot, shader
interpolation, rasterization, and quantization here are performed by the chosen Vulkan driver;
bit-exact CPU image equality is not a requirement. A software Vulkan ICD is legitimate
offscreen evidence, not a discrete/mobile GPU benchmark.

ABQ1 is 4 bytes `ABQ1`, LE u32 width, height, count, and exactly count quad records
(each 16 LE IEEE-f32 fields + LE u32 flags in the public C11 V1 field order). Counts are
1..16384 and dimensions 1..2048. Nonfinite scalars, invalid colors/UVs, non-solid flags,
out-of-bounds geometry, extra bytes and truncated files fail before Vulkan is loaded.

From repo root with Vulkan development headers and a graphics ICD:

```sh
c++ -std=c++17 -O2 -Wall -Wextra -Wpedantic -Werror \
  -I engine/eidolith-ffi/include -I native/lumen \
  apps/aetherbox/native/lumen_proof.cpp -ldl -o /tmp/aetherbox-lumen-proof
/tmp/aetherbox-lumen-proof /tmp/frame.abq1 /tmp/frame-vulkan.ppm --validate-only
/tmp/aetherbox-lumen-proof /tmp/frame.abq1 /tmp/frame-vulkan.ppm
```

With only the NDK, copy its sysroot `vulkan/` and `vk_video/` header directories into
a scratch include directory and pass that via `-I`; don't use the entire Android sysroot
as a Linux GCC include path. No ICD or compatible loader returns 77 (not a pass).
Only successful draw/readback, non-clear output and a successful PPM write yield a pass.

## Interactive Linux window

```sh
cargo build --locked --offline --manifest-path apps/aetherbox/Cargo.toml
/tmp/aetherbox-lumen-proof --live "$(realpath apps/aetherbox/target/debug/aetherbox)" 4507
```

Requires the SDL2 runtime (`libSDL2-2.0.so.0`), an active X11/Wayland session,
and a Vulkan graphics/present queue with swapchain blit support. No SDL2 development
headers are required. This mode runs the safe Rust app as a local child with a bounded
ABQ1 socket protocol. SDL never generates or edits terrain. The selected power is shown
in the title; 1 raise, 2 lower, 3 rain, 4 quench, 5 ignite, 6 bloom, 7 lava,
8 blight. Left click casts, right drag pans, plus/minus zoom about the pointer,
Space pauses/resumes stepping, N advances one tick, Escape quits. The world stays
paused initially. No GPU path depends on a PPM file.

This deliberately synchronous milestone uses a transient LUMEN render target and Vulkan
blit into a real FIFO swapchain on changes only. WSI queue acceptance isn't panel
scanout, throughput, or production pacing. Keep window axes at or below 2048;
mobile presentation and Vulkan performance are separate gates.

### Procedural studio and world commands
Live mode requests the authoritative app's `ATLAS` once (ABA1, LE u32 width, height
and exact RGBA8 byte count, max 1024 px per axis) and then `STUDIO_FRAME` at the
drawable size. Only solid selector 0 and sprite-atlas selector 2 are accepted.
The same real texture is bound to the stock LUMEN descriptors; selector 2 samples it.
Procedural terrain/prop/creature quads come from Rust, not the SDL host.

I inspects the tile below the pointer (window title and terminal). F founds a settlement
of the culture selected by C; G spawns the species chosen by V. A cycles the five staged
ages. M opts into audio or mutes it; it starts muted, plays only Rust-generated event
cues, drains previously queued server events on enable, and won't queue a cue more than
twice a second. Missing SDL audio does not prevent graphics.

Linux can also test the full framed child/atlas path without a window:

```sh
/tmp/aetherbox-lumen-proof --studio-proof \
  "$(realpath apps/aetherbox/target/debug/aetherbox)" /tmp/frame-studio-vulkan.ppm 4507
```

This requires successful rendering and readback of the **actual procedural texture**.
The same frame is drawn again with every texture selector cleared; zero changed pixels
fails qualification. The comparison is against the no-texture GPU variant, not a CPU
image. The run does not create a window or establish WSI acceptance.

## Display-server-free Linux WSI proof

```sh
env -u DISPLAY -u WAYLAND_DISPLAY /tmp/aetherbox-lumen-proof --headless-wsi \
  "$(realpath apps/aetherbox/target/debug/aetherbox)" 4507 continents
```

Requires a Vulkan ICD exposing `VK_EXT_headless_surface`, `VK_KHR_surface`, and
`VK_KHR_swapchain`, plus a graphics/present queue and compatible blit formats. There
is no SDL window or display-server connection. The local game child supplies native
terrain, procedural atlas and quad packets. The renderer acquires an image, submits
the stock LUMEN draw and blits its RGBA render target to the actual swapchain image,
then presents with an image-owned semaphore. A readback of that same **source** image
checks non-flat, changing pixels; this is not swapchain readback or panel scanout.

The proof counts eight accepted presents and recreates the swapchain
(requested 512×384 then 384×512; check `recreated_extent=yes` for a verified
resolution change). The success line is `AETHERB0X_HEADLESS_WSI_PASS`; exit code
77 is unsupported, not a pass. Software Vulkan validation of this path does not
verify a display compositor, Android, actual refresh rate, or panel output.

To combine the same WSI path with a live 10,000-actor ecology fixture:

```sh
env -u DISPLAY -u WAYLAND_DISPLAY /tmp/aetherbox-lumen-proof --headless-ecology-wsi \
  "$(realpath apps/aetherbox/target/debug/aetherbox)" 4507 box
```

Requires a real `POPULATE 10000` admission receipt, then samples
`POPULATION` after each native step used by the eight accepted presents.
Check `AETHERB0X_HEADLESS_ECOLOGY_WSI_PASS` in addition to the ordinary
WSI gate. The sampled advance count is the app's budgeted actor updates
per tick, not a claim that 10,000 actors are actively updated or drawn every
frame. This is an off-display swapchain and does not measure FPS.
