# Run only on an isolated, disposable emulator. All Android calls name one serial.
# Native process capture of PNG files uses PowerShell 7.4+ binary redirection.
#Requires -Version 7.4
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidatePattern('^emulator-[0-9]+$')][string]$Serial,
    [Parameter(Mandatory)][string]$Out,
    [ValidateSet('Upgrade','Journey','JourneyOnly','Unfolded','Everbloom','UpgradeOnly','BaselineOnly','ResumeUpgrade')][string]$Mode='Journey',
    [Alias('P')][ValidateRange(1,65535)][int]$Port=5037,
    [string]$Adb='adb.exe',
    [string]$Evidence
)
$ErrorActionPreference='Stop'
$PSNativeCommandUseErrorActionPreference=$true
$Out=(Resolve-Path -LiteralPath $Out).Path
if(-not $Evidence){$Evidence=Join-Path $Out 'evidence'}
$Evidence=(New-Item -ItemType Directory -Path $Evidence -Force).FullName
$target=@('-P',[string]$Port,'-s',$Serial)
if((& $Adb @target shell getprop ro.kernel.qemu).Trim() -ne '1'){throw 'Emulator identity not confirmed'}
$pkg='com.shamelessabyss.aetherbox'
function Invoke-PlayerPhase([string]$Phase){
    $log=Join-Path $Evidence "$Phase.txt"
    & $Adb @target shell am instrument -w -r -e phase $Phase "$pkg.tests/.PlayerJourney" |
        Tee-Object -FilePath $log | ForEach-Object {
            Write-Host $_
            if($_ -match '^INSTRUMENTATION_STATUS: shot=([a-z0-9-]+)$'){
                $image=Join-Path $Evidence "$($Matches[1]).png"
                & $Adb @target exec-out screencap -p > $image
                if((Get-Item -LiteralPath $image).Length -eq 0){throw "No screenshot for $Phase"}
            }
        }
    if(-not (Select-String -LiteralPath $log -Pattern "OMNI_PASS $Phase" -SimpleMatch) -or
       -not (Select-String -LiteralPath $log -Pattern '^INSTRUMENTATION_CODE: -1$')){
        throw "Failed $Phase. See $log"
    }
}
if($Mode -in @('Upgrade','Journey','BaselineOnly')){
    $installed=& $Adb @target shell pm list packages
    if($installed -contains "package:$pkg" -or $installed -contains "package:$pkg.tests"){
        throw 'Use a fresh emulator. An existing app will not be replaced.'
    }
    $base=if($Mode -eq 'Journey'){'candidate'}else{'baseline'}
    & $Adb @target install "$Out/$base.apk"
    & $Adb @target install -t "$Out/instrumentation.apk"
}
if($Mode -in @('Upgrade','BaselineOnly')){Invoke-PlayerPhase 'baseline'}
if($Mode -in @('Upgrade','ResumeUpgrade')){
    $baseline=Select-String -LiteralPath "$Evidence/baseline.txt" -Pattern '^INSTRUMENTATION_RESULT: legacy=([a-f0-9]{64})$'
    if(-not $baseline){throw 'Missing successful baseline save digest'}
    & $Adb @target install -r "$Out/candidate.apk"
}
if($Mode -in @('Upgrade','UpgradeOnly','ResumeUpgrade')){
    Invoke-PlayerPhase 'upgrade'
    if($Mode -ne 'UpgradeOnly'){
        $upgraded=Select-String -LiteralPath "$Evidence/upgrade.txt" -Pattern '^INSTRUMENTATION_RESULT: legacy=([a-f0-9]{64})$'
        if(-not $upgraded -or $baseline.Line -ne $upgraded.Line){throw 'Baseline slot changed across update'}
    }
}
if($Mode -in @('Upgrade','Journey','JourneyOnly')){Invoke-PlayerPhase 'journey'}
if($Mode -eq 'Unfolded'){Invoke-PlayerPhase 'unfolded'}
if($Mode -eq 'Everbloom'){Invoke-PlayerPhase 'everbloom'}
