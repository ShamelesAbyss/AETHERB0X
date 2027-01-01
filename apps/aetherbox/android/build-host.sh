#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail
: "${ANDROID_SDK_ROOT:?Set ANDROID_SDK_ROOT to existing Android SDK with platform and Build Tools 35}"
: "${JAVA_HOME:?Set JAVA_HOME to an existing JDK 21}"
[[ $# == 1 ]] || { echo "usage: build-host.sh <scratch-output-dir>" >&2; exit 2; }
mkdir -p "$1"
out="$(cd "$1" && pwd -P)"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd -P)"
repo="$(cd "$here/../../.." && pwd -P)"
tools="$ANDROID_SDK_ROOT/ndk/27.2.12479018/toolchains/llvm/prebuilt/linux-x86_64/bin"
ver="${ANDROID_BUILD_TOOLS:-35.0.0}"
platform="$ANDROID_SDK_ROOT/platforms/android-35/android.jar"
mkdir -p "$out/classes" "$out/dex"
abi="${ANDROID_ABI:-arm64-v8a}"
case "$abi" in
  arm64-v8a)
    target=aarch64-linux-android
    export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$tools/${target}26-clang" ;;
  x86_64)
    target=x86_64-linux-android
    export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$tools/${target}26-clang"
    echo "x86_64 is for disposable emulators only" ;;
  *) echo "Unsupported Android ABI: $abi" >&2; exit 2 ;;
esac
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$out/cargo}"
bash "$here/tests/qualify_new_world.sh"
cargo build --manifest-path "$here/rust/Cargo.toml" --offline --locked --target "$target" --release
"$tools/${target}26-clang++" -std=c++17 -O2 -Wall -Wextra -Werror \
  -Wno-missing-field-initializers -fvisibility=hidden -static-libstdc++ -shared "-Wl,--no-undefined,-z,max-page-size=16384" \
  -I "$repo/native/lumen" "$here/aetherbox_jni.cpp" "$repo/native/lumen/eidolith_lumen_vk.cpp" \
  "$CARGO_TARGET_DIR/$target/release/libaetherbox_android_host.a" \
  -landroid -lvulkan -llog -o "$out/libaetherbox_android.so"
mapfile -d '' sources < <(find "$here/src" -type f -name '*.java' -print0)
"$JAVA_HOME/bin/javac" -encoding UTF-8 -proc:none -source 8 -target 8 -Xlint:-options \
  -classpath "$platform" -h "$out/jni" -d "$out/classes" "${sources[@]}"
mapfile -d '' classes < <(find "$out/classes" -type f -name '*.class' -print0)
"$JAVA_HOME/bin/java" -cp "$ANDROID_SDK_ROOT/build-tools/$ver/lib/d8.jar" com.android.tools.r8.D8 \
  --release --min-api 26 --lib "$platform" --output "$out/dex" "${classes[@]}"
"$tools/llvm-readelf" -lW "$out/libaetherbox_android.so" | awk '/LOAD/ {seen=1; print; if ($NF!="0x4000") fail=1} END {exit (!seen || fail)}'
exports=$("$tools/llvm-nm" --dynamic --defined-only "$out/libaetherbox_android.so" | grep ' Java_com_shamelessabyss_aetherbox_')
printf '%s\n' "$exports"
[[ $(printf '%s\n' "$exports" | wc -l) -eq 31 ]] || { echo "Unexpected AETHERB0X JNI export count (expected 31)" >&2; exit 1; }
# Compare the entire Java contract. An old, unused export can mask a missing new one.
header="$out/jni/com_shamelessabyss_aetherbox_WorldActivity.h"
grep -o 'Java_com_shamelessabyss_aetherbox_WorldActivity_[[:alnum:]_]*' "$header" | LC_ALL=C sort > "$out/jni/expected.txt"
awk '{print $NF}' <<< "$exports" | LC_ALL=C sort > "$out/jni/actual.txt"
diff -u "$out/jni/expected.txt" "$out/jni/actual.txt"
grep -q '_WorldActivity_inspectorReport$' <<< "$exports"
grep -q '_WorldActivity_surveyReport$' <<< "$exports"
grep -q '_WorldActivity_specimenStudio$' <<< "$exports"
echo "Compile-only host artifacts: $out/libaetherbox_android.so and $out/dex/classes.dex (no APK or signing)"
if [[ "${ANDROID_STATIC_PACKAGE_CHECK:-0}" == 1 ]]; then
  bt="$ANDROID_SDK_ROOT/build-tools/$ver"
  mkdir -p "$out/static/lib/$abi"
  cp "$out/libaetherbox_android.so" "$out/static/lib/$abi/"
  cp "$out/dex/classes.dex" "$out/static/"
  rm -f "$out/static/host-base.zip" "$out/aetherbox-host-unsigned-static.apk"
  "$bt/aapt2" compile --dir "$here/res" -o "$out/static/resources.zip"
  "$bt/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" "$out/static/resources.zip" -o "$out/static/host-base.zip"
  (cd "$out/static" && zip -q -0 host-base.zip classes.dex "lib/$abi/libaetherbox_android.so")
  "$bt/zipalign" -P 16 -f 4 "$out/static/host-base.zip" "$out/aetherbox-host-unsigned-static.apk"
  "$bt/zipalign" -P 16 -c 4 "$out/aetherbox-host-unsigned-static.apk"
  "$bt/aapt2" dump badging "$out/aetherbox-host-unsigned-static.apk" |
    grep -E "^(package:|sdkVersion:|targetSdkVersion:|native-code:|launchable-activity:)"
  echo "Unsigned static package check only. Do not distribute."
fi
