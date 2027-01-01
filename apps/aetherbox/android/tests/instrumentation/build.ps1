# Disposable emulator artifacts only. Never use the release keystore here.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Sdk,
    [Parameter(Mandatory)][string]$Out,
    [string]$Candidate,
    [string]$Baseline,
    [string]$BuildTools='35.0.0'
)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$bt=Join-Path $Sdk "build-tools/$BuildTools"
$platform=Join-Path $Sdk 'platforms/android-35/android.jar'
if(Test-Path -LiteralPath $Out){throw 'Choose a new, empty output path.'}
$Out=(New-Item -ItemType Directory -Path $Out).FullName
$classes=(New-Item -ItemType Directory -Path "$Out/classes").FullName
$dex=(New-Item -ItemType Directory -Path "$Out/dex").FullName
& javac -encoding UTF-8 -proc:none -source 8 -target 8 '-Xlint:-options' -classpath $platform -d $classes "$PSScriptRoot/PlayerJourney.java"
$files=@(Get-ChildItem $classes -Filter '*.class' -File -Recurse | Select-Object -ExpandProperty FullName)
& java -cp "$bt/lib/d8.jar" com.android.tools.r8.D8 --release --min-api 26 --lib $platform --output $dex @files
& "$bt/aapt2.exe" link -I $platform --manifest "$PSScriptRoot/AndroidManifest.xml" -o "$Out/raw.zip"
& jar uf "$Out/raw.zip" -C $dex classes.dex
& "$bt/zipalign.exe" -P 16 4 "$Out/raw.zip" "$Out/instrumentation-unsigned.apk"

$pass=Join-Path $Out 'pass'
[IO.File]::WriteAllText($pass,[Guid]::NewGuid().ToString('N'),[Text.Encoding]::ASCII)
& keytool -genkeypair -alias emulator -dname 'CN=AETHERB0X Disposable Emulator' -keyalg RSA -keysize 2048 -validity 2 -storetype PKCS12 -keystore "$Out/emulator.p12" '-storepass:file' $pass
function New-EmulatorPackage([string]$Source,[string]$Name,[int]$Version) {
    if($Version -gt 0){
        $meta=& "$bt/aapt2.exe" dump badging $Source
        if(-not ($meta -match "package: name='com\.shamelessabyss\.aetherbox' versionCode='$Version'")){throw "Unexpected $Name application/version"}
        if(-not ($meta -match "native-code: 'x86_64'")){throw "Expected x86_64 $Name"}
        $PSNativeCommandUseErrorActionPreference=$false
        & java -jar "$bt/lib/apksigner.jar" verify $Source *> $null
        $signed=$LASTEXITCODE -eq 0
        $PSNativeCommandUseErrorActionPreference=$true
        if($signed){throw "Expected an unsigned $Name package"}
    }
    & "$bt/zipalign.exe" -P 16 -c 4 $Source
    & java -jar "$bt/lib/apksigner.jar" sign --ks "$Out/emulator.p12" --ks-pass "file:$pass" --out "$Out/$Name.apk" $Source
    & java -jar "$bt/lib/apksigner.jar" verify --print-certs "$Out/$Name.apk"
}
New-EmulatorPackage "$Out/instrumentation-unsigned.apk" 'instrumentation' 0
if($Baseline){New-EmulatorPackage $Baseline 'baseline' 4}
if($Candidate){New-EmulatorPackage $Candidate 'candidate' 5}
