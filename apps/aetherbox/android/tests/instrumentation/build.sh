#!/usr/bin/env bash
# One throwaway test key per build. Never package the scratch directory.
set -euo pipefail
umask 077
here="$(cd "$(dirname "$0")" && pwd -P)"
out="${1:?required scratch directory}"
sdk="${ANDROID_HOME:-${ANDROID_SDK_ROOT:?required Android SDK}}"
bt="$sdk/build-tools/${ANDROID_BUILD_TOOLS:-35.0.0}"
platform="$sdk/platforms/android-35/android.jar"
mkdir -p "$out"
mkdir "$out/classes" "$out/dex"
test ! -e "$out/emulator.p12"
javac -encoding UTF-8 -proc:none -source 8 -target 8 -Xlint:-options -classpath "$platform" -d "$out/classes" "$here/PlayerJourney.java"
mapfile -d '' classes < <(find "$out/classes" -name '*.class' -print0)
java -cp "$bt/lib/d8.jar" com.android.tools.r8.D8 --release --min-api 26 --lib "$platform" --output "$out/dex" "${classes[@]}"
"$bt/aapt2" link -I "$platform" --manifest "$here/AndroidManifest.xml" -o "$out/raw.zip"
(cd "$out" && zip -q -j raw.zip dex/classes.dex)
"$bt/zipalign" -P 16 4 "$out/raw.zip" "$out/instrumentation-unsigned.apk"
openssl rand -hex 24 > "$out/pass"
keytool -genkeypair -alias emulator -dname 'CN=AETHERB0X Disposable Emulator' -keyalg RSA -keysize 2048 -validity 2 -storetype PKCS12 -keystore "$out/emulator.p12" -storepass:file "$out/pass"
"$bt/apksigner" sign --ks "$out/emulator.p12" --ks-pass "file:$out/pass" --out "$out/instrumentation.apk" "$out/instrumentation-unsigned.apk"
"$bt/apksigner" verify "$out/instrumentation.apk"
