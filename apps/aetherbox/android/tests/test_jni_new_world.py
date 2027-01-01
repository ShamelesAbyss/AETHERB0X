#!/usr/bin/env python3
"""Compile the production JNI forwarding function with owner/renderer doubles.

Rust host tests exercise world creation itself; this detects JNI admitting a
strict subset of its request contract. It does not run Android or Vulkan.
"""
import os
from pathlib import Path
import subprocess
import tempfile

SOURCE = Path(__file__).resolve().parents[1] / "aetherbox_jni.cpp"
SIGNATURE = 'extern "C" JNIEXPORT jint JNICALL APP(newWorld)('
NEXT = 'extern "C" JNIEXPORT jboolean JNICALL APP(restore)('

PRELUDE = r"""
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <memory>
#include <initializer_list>
struct JNIEnv {};
using jclass = void*;
using jlong = std::int64_t;
using jint = std::int32_t;
using jboolean = bool;
constexpr jboolean JNI_TRUE = true;
#define JNIEXPORT
#define JNICALL
#define APP(name) name
struct AppWorld { uint32_t request; };
struct Host {
    AppWorld* world;
    int* renderer;
    int gallery_pose = -1;
    bool fallback_renderer = false;
    bool scene_ready = true;
};
Host* host(jlong key) { return reinterpret_cast<Host*>(key); }
static uint32_t seen = 0;
static unsigned calls = 0;
static bool allow_atlas = true;
static bool scene = false;
AppWorld* ab_android_create_sized(uint64_t seed,uint32_t preset,bool ecology,uint32_t side) {
    ++calls; seen = preset;
    const bool regular = ((preset <= 5) || (preset >= 0x100 && preset <= 0x105))
                         && (side == 64 || side == 96 || side == 128);
    const bool scenario = (preset == 8 && seed == 7433 && side == 64 && !ecology);
    const bool forged = (preset & 0x2500) == 0x2500 && !ecology
        && (preset & 255) >= 10 && (preset & 255) <= 16
        && (side == 64 || side == 96 || side == 128 || side == 256)
        && seed == UINT64_C(13762283057876645407);
    return regular || scenario || forged ? new AppWorld{preset} : nullptr;
}
void ab_android_destroy(AppWorld* w) { delete w; }
bool uploadAtlas(int&,AppWorld*) { return allow_atlas; }
uint32_t ab_android_population_count(AppWorld*) { return 0; }
void ab_android_scene_ready(AppWorld*,bool ready) { scene = ready; }
void require(bool condition, const char* reason) {
    if (!condition) { std::fprintf(stderr, "%s\n", reason); std::exit(1); }
}
"""

CASES = r"""
int main() {
    int renderer = 0;
    Host h{new AppWorld{0x100}, &renderer};
    const jlong p = reinterpret_cast<jlong>(&h);
    require(newWorld(nullptr, nullptr, p, 4507, 0x100, false, 64) == 0,
            "JNI refused a normal V020 world before Rust could create it");
    require(seen == 0x100 && h.world->request == 0x100 && scene,
            "normal V020 request was not forwarded intact and installed");
    require(newWorld(nullptr, nullptr, p, 7433, 8, false, 64) == 0,
            "JNI refused the Three Hearths starter request");
    require(seen == 8 && h.world->request == 8, "starter request changed at JNI");
    require(newWorld(nullptr, nullptr, p, 4507, 3, false, 128) == 0,
            "legacy regular world stopped working");
    for (jint side : {64, 96, 128}) {
        for (jint preset = 0; preset < 6; ++preset) {
            for (jint rules : {0, 0x100}) {
                require(newWorld(nullptr, nullptr, p, 4507, rules | preset, false, side) == 0
                        && seen == static_cast<uint32_t>(rules | preset), "regular preset and size matrix");
            }
        }
    }
    // The photographed unsigned seed has its sign bit set in Java's jlong.
    constexpr jlong wide = -4684461015832906209LL;
    for (jint side : {64, 96, 128, 256}) {
        for (jint flags : {0x270a, 0x2f0b, 0x670c, 0x6f0d, 0x270e, 0x270f, 0x2510}) {
            require(newWorld(nullptr, nullptr, p, wide, flags, false, side) == 0
                    && h.world->request == static_cast<uint32_t>(flags), "Worldforge selector or high seed lost");
        }
    }
    const auto* before = h.world;
    require(newWorld(nullptr, nullptr, p, wide, 0x270a, true, 64) == -1
            && h.world == before, "mass fixture replaced a Worldforge world");
    require(newWorld(nullptr, nullptr, p, 4507, 0x200, false, 64) == -1,
            "Rust's rejection was not honored");
    require(h.world == before, "rejected world replaced the active world");
    require(newWorld(nullptr, nullptr, p, 1, 8, false, 64) == -1,
            "invalid scenario parameters accepted");
    const auto count = calls;
    require(newWorld(nullptr, nullptr, p, 4507, -1, false, 64) == -1 && calls == count,
            "negative JNI input was forwarded");
    allow_atlas = false;
    require(newWorld(nullptr, nullptr, p, 4507, 0x101, false, 96) == -2 && h.world == before,
            "failed atlas upload replaced the previous world");
    h.fallback_renderer = true;
    require(newWorld(nullptr, nullptr, p, 4507, 0x101, false, 96) == -3 && h.world == before,
            "world changed during renderer recovery");
    ab_android_destroy(h.world);
    std::puts("PASS JNI Worldforge, full seed, V020, historical starters, legacy, and atomic refusal");
}
"""

with tempfile.TemporaryDirectory(prefix="aether-jni-new-world-") as out:
    src = Path(out) / "probe.cpp"
    exe = Path(out) / "probe"
    production = SOURCE.read_text(encoding="utf-8")
    body = production[production.index(SIGNATURE) : production.index(NEXT)]
    src.write_text(PRELUDE + body + CASES, encoding="utf-8")
    compiler = os.environ.get("CXX", "c++")
    if Path(compiler).name.lower() in ("cl", "cl.exe"):
        exe = exe.with_suffix(".exe")
        args = ["/nologo", "/EHsc", "/std:c++17", "/W4", "/WX",
                str(src), "/Fe:" + str(exe), "/Fo:" + str(exe.with_suffix(".obj"))]
    else:
        args = ["-std=c++17", "-Wall", "-Wextra", "-Werror", str(src), "-o", str(exe)]
    subprocess.run([compiler, *args], check=True)
    subprocess.run([str(exe)], check=True)
