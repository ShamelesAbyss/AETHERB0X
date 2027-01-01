#!/usr/bin/env bash
# Test-only pair. Refuse production-signed inputs.
set -euo pipefail
umask 077
baseline="${1:?baseline unsigned APK}"
candidate="${2:?candidate unsigned APK}"
out="${3:?build.sh scratch directory}"
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:?required Android SDK}}"
bt="$sdk/build-tools/${ANDROID_BUILD_TOOLS:-35.0.0}"
digest() {
  "$bt/apksigner" verify --print-certs "$1" | awk '/Signer #1 certificate SHA-256 digest:/{print $NF}'
}
expected="$(digest "$out/instrumentation.apk")"
[[ "$expected" =~ ^[0-9a-fA-F]{64}$ ]]
sign_test() {
  local src="$1" name="$2" version="$3"
  local metadata
  metadata="$("$bt/aapt2" dump badging "$src")"
  grep -Fq "package: name='com.shamelessabyss.aetherbox' versionCode='$version'" <<< "$metadata"
  grep -Fq "native-code: 'x86_64'" <<< "$metadata"
  "$bt/zipalign" -P 16 -c 4 "$src"
  if "$bt/apksigner" verify "$src" >/dev/null 2>&1; then echo "Expected unsigned $name" >&2; exit 1; fi
  [[ ! -e "$out/$name.apk" ]]
  "$bt/apksigner" sign --ks "$out/emulator.p12" --ks-pass "file:$out/pass" --out "$out/$name.apk" "$src"
  [[ "$(digest "$out/$name.apk")" == "$expected" ]]
}
sign_test "$baseline" baseline 4
sign_test "$candidate" candidate 5
echo "Verified disposable APK signer $expected"
