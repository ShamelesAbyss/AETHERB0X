#Requires -Version 7.4
# Clean Windows release build. Never opens a keystore or starts ADB.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Out, [string]$Sdk=$env:ANDROID_SDK_ROOT)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
if(!$Sdk -or (Test-Path -LiteralPath $Out)){throw 'Specify an Android SDK and a fresh output directory'}
$app=$PSScriptRoot
$repo=(Resolve-Path "$app/../../..").Path
$engine="$repo/native/lumen"
$bt="$Sdk/build-tools/35.0.0"
$platform="$Sdk/platforms/android-35/android.jar"
$ndk="$Sdk/ndk/27.2.12479018/toolchains/llvm/prebuilt/windows-x86_64/bin"
$Out=(New-Item -ItemType Directory -Path $Out).FullName
$null=New-Item -ItemType Directory -Path "$Out/dex","$Out/classes"
$native="$Out/libaetherbox_android.so"
$unsigned="$Out/AETHERB0X-v0.10.0-arm64-unsigned.apk"
$env:CARGO_TARGET_DIR="$Out/cargo"
$env:CARGO_INCREMENTAL='0'
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ndk/aarch64-linux-android26-clang.cmd"
$env:CARGO_ENCODED_RUSTFLAGS=@("--remap-path-prefix=$repo=/src/aetherbox","--remap-path-prefix=$Out=/build","--remap-path-prefix=$env:USERPROFILE=/builder") -join [char]31
& cargo build --manifest-path "$app/rust/Cargo.toml" --release --locked --offline --target aarch64-linux-android
$archive="$Out/cargo/aarch64-linux-android/release/libaetherbox_android_host.a"
& "$ndk/aarch64-linux-android26-clang++.cmd" -std=c++17 -O2 -Wall -Wextra -Werror -Wno-missing-field-initializers -fvisibility=hidden -static-libstdc++ -shared '-Wl,--no-undefined,-z,max-page-size=16384' "-ffile-prefix-map=$repo=/src/aetherbox" -I $engine "$app/aetherbox_jni.cpp" "$engine/eidolith_lumen_vk.cpp" $archive -landroid -lvulkan -llog -o $native
$loads=@(& "$ndk/llvm-readelf.exe" -lW $native | Where-Object {$_ -match '^\s+LOAD\s'})
$exports=@(& "$ndk/llvm-nm.exe" --defined-only --dynamic $native | Where-Object {$_ -match ' Java_com_shamelessabyss_aetherbox_'})
if($loads.Count -ne 4 -or ($loads -notmatch '0x4000\s*$') -or $exports.Count -ne 31){throw 'ELF or JNI contract changed'}
if(!(& "$ndk/llvm-readelf.exe" -h $native | Select-String 'Machine:\s+AArch64')){throw 'Expected AArch64'}
$loads
"JNI exports verified $($exports.Count)"
$javaFiles=@(Get-ChildItem -LiteralPath "$app/src" -Recurse -Filter '*.java' | Sort-Object FullName | Select-Object -ExpandProperty FullName)
& javac -encoding UTF-8 -proc:none -source 8 -target 8 '-Xlint:-options' -classpath $platform -h "$Out/jni" -d "$Out/classes" @javaFiles
$header=Get-Content -Raw -LiteralPath "$Out/jni/com_shamelessabyss_aetherbox_WorldActivity.h"
$declared=@([regex]::Matches($header,'Java_com_shamelessabyss_aetherbox_WorldActivity_\w+') | ForEach-Object { $_.Value })
$linked=@($exports | ForEach-Object { ($_.Trim() -split '\s+')[-1] })
if(Compare-Object -CaseSensitive -ReferenceObject $declared -DifferenceObject $linked){throw 'Java and JNI method names differ'}
$classes=@(Get-ChildItem -LiteralPath "$Out/classes" -Recurse -Filter '*.class' | Sort-Object FullName | Select-Object -ExpandProperty FullName)
& java -cp "$bt/lib/d8.jar" com.android.tools.r8.D8 --release --min-api 26 --lib $platform --output "$Out/dex" @classes
& "$bt/aapt2.exe" compile --dir "$app/res" -o "$Out/resources.zip"
& "$bt/aapt2.exe" link -I $platform --manifest "$app/AndroidManifest.xml" "$Out/resources.zip" -o "$Out/base.apk"
& python "$app/package_arm64.py" "$Out/base.apk" "$Out/dex/classes.dex" $native "$Out/unaligned.apk"
& "$bt/zipalign.exe" -P 16 4 "$Out/unaligned.apk" $unsigned
& "$bt/zipalign.exe" -P 16 -c 4 $unsigned
$meta=& "$bt/aapt2.exe" dump badging $unsigned
if(!($meta -match "^package: name='com\.shamelessabyss\.aetherbox' versionCode='11' versionName='0\.10\.0'") -or !($meta -match "^native-code:\s+'arm64-v8a'\s*$")){throw 'Unexpected identity'}
$meta | Where-Object {$_ -match '^(package:|sdkVersion:|targetSdkVersion:|native-code:|launchable-activity:|uses-feature:)'}
"Unsigned SHA-256 $((Get-FileHash -LiteralPath $unsigned).Hash)"
