#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# A fresh, named API 35 emulator only. Run the actual launcher package and a
# separate signed instrumentation driver. Never use the production certificate.
set -euo pipefail
[[ $# == 2 ]] || { echo "usage: journey.sh <test-apks> <fresh-evidence-directory>" >&2; exit 2; }
tests="$(cd "$1" && pwd -P)"
mkdir -p "$2"
out="$(cd "$2" && pwd -P)"
here="$(cd "$(dirname "$0")" && pwd -P)"
instr="$here/instrumentation"
# Refuses an unset / physical serial before the first adb request. Every
# subsequent call carries the selected serial, including the failure trap.
source "$instr/emulator.sh"
device() { timeout 15s adb -s "$serial" "$@"; }
prop() { device shell getprop "$1" | tr -d '\r'; }
# Prefer the boot property. Some hosted images disable console commands.
avd="$(prop ro.boot.qemu.avd_name)"
if [[ -z "$avd" ]]; then
  avd="$(device emu avd name | tr -d '\r' | sed -n '1p')"
fi
[[ "$avd" == aetherbox-journey ]] || { echo "Unexpected AVD: $avd" >&2; exit 1; }
[[ "$(prop ro.build.version.sdk)" == 35 && "$(prop ro.product.cpu.abi)" == x86_64 ]]
[[ "$(prop sys.boot_completed)" == 1 ]]
packages="$(device shell pm list packages | tr -d '\r')"
if grep -Eq '^package:com\.shamelessabyss\.aetherbox(\.tests)?$' <<< "$packages"; then
  echo "Refusing to change a guest with an existing player or driver" >&2
  exit 1
fi
for phase in upgrade journey unfolded; do
  [[ ! -e "$out/$phase" ]] || { echo "Refusing stale evidence for $phase" >&2; exit 1; }
done
for tool in ffprobe ffmpeg python3; do command -v "$tool" >/dev/null; done
(
  cd "$tests"
  sha256sum dominion.apk baseline.apk candidate.apk instrumentation.apk
) >"$out/packages.sha256"
{
  echo "$serial $avd"
  prop ro.build.fingerprint
  device shell wm size
  device shell wm density
  device shell pm list features
} >"$out/guest.txt"
grep -Fq 'android.hardware.vulkan.version' "$out/guest.txt"

log_job=
record_job=
movie="/sdcard/aetherbox-journey-$$.mp4"
pidfile="/data/local/tmp/aetherbox-screenrecord-$$.pid"
stop_recording() {
  [[ -n "$record_job" ]] || return 0
  local pid
  pid="$(device shell cat "$pidfile" 2>/dev/null | tr -d '\r' || true)"
  # Interrupt only our own screenrecord so it can write the MP4 index.
  if [[ "$pid" =~ ^[0-9]+$ ]]; then
    device shell "if [ \"\$(cat /proc/$pid/comm 2>/dev/null)\" = screenrecord ]; then kill -2 $pid; fi" || true
  fi
  wait "$record_job" || true
  record_job=
  timeout 45s adb -s "$serial" pull "$movie" "$out/journey.mp4"
}
finish() {
  local status=$?
  trap - EXIT
  set +e
  stop_recording
  device exec-out screencap -p >"$out/end.png"
  device shell dumpsys activity exit-info "$package" >"$out/exit-info.txt"
  device shell dumpsys SurfaceFlinger --list >"$out/layers.txt"
  device shell dumpsys window windows >"$out/focus.txt"
  if [[ -n "$log_job" ]]; then kill "$log_job" 2>/dev/null; wait "$log_job"; fi
  exit "$status"
}
trap finish EXIT
adb -s "$serial" logcat -v threadtime -s EIDOLITH-LUMEN:I AndroidRuntime:E Vulkan:E libc:F ActivityManager:W >"$out/guest.log" &
log_job=$!
# Start in portrait at boot. Avoid resizing a busy launcher during setup.
for scale in animator_duration_scale transition_animation_scale window_animation_scale; do
  device shell settings put global "$scale" 0
done
device shell settings put secure immersive_mode_confirmations confirmed
device shell wm dismiss-keyguard
device shell wm size | tr -d '\r' | grep -Fx 'Physical size: 864x1728'
device shell wm density | tr -d '\r' | grep -Fx 'Physical density: 320'
sleep 12
if [[ "${AETHERBOX_CHECKPOINT_JOURNEY:-0}" == 1 ]]; then
  timeout 540s bash "$instr/run-checkpoints.sh" "$tests" "$out/checkpoint"
  echo "AETHERB0X_CHECKPOINT_PASS api=35 abi=x86_64 fresh=1 cold=5 private_tick=42" | tee "$out/result.txt"
  exit 0
fi
timeout 540s bash "$instr/run-upgrade.sh" "$tests" "$out/upgrade" | tee "$out/upgrade.log"
device shell dumpsys package "$package" >"$out/installed.txt"
grep -Eq 'versionCode=11([[:space:]]|$)' "$out/installed.txt"
grep -Eq 'versionName=0[.]10[.]0([[:space:]]|$)' "$out/installed.txt"

# One uncut guest recording across live inputs. Do not replace failed video
# with a slideshow of the independently collected screenshots.
timeout 185s adb -s "$serial" shell \
  "echo \$\$ >$pidfile; exec screenrecord --size 720x1440 --bit-rate 4500000 --time-limit 175 $movie" \
  >"$out/record.log" 2>&1 &
record_job=$!
sleep 1
# Guest screenrecord stops at its own time limit. Let slow software
# Vulkan hosts finish the independent save and restore assertions.
timeout 420s bash "$instr/run-phase.sh" journey "$out/journey"
stop_recording

# Cold-open the same shelf with a tablet-like viewport. No app data is cleared.
device shell am force-stop "$package"
device shell wm size 1024x1000
device shell wm density 216
sleep 3
timeout 300s bash "$instr/run-phase.sh" unfolded "$out/unfolded"
saved="$(sed -n 's/^INSTRUMENTATION_RESULT: worldforge=//p' "$out/journey/journey.txt")"
reopened="$(sed -n 's/^INSTRUMENTATION_RESULT: worldforge=//p' "$out/unfolded/unfolded.txt")"
[[ "$saved" =~ ^[0-9a-f]{64}$ && "$saved" == "$reopened" ]]
for phase in journey unfolded; do
  grep -Fxq "INSTRUMENTATION_RESULT: worldforge_seed=13762283057876645407" "$out/$phase/$phase.txt"
  # The historical audit receipt is an alias of this same verified save.
  grep -Fxq "INSTRUMENTATION_RESULT: watershed=$saved" "$out/$phase/$phase.txt"
done
echo "$saved  Shattered-Seas-13762283057876645407" >"$out/reopened.sha256"
grep -Fq 'LUMEN GPU pipeline device ready:' "$out/guest.log"
ffprobe -v error -select_streams v:0 -show_entries stream=codec_name,width,height,duration \
  -of json "$out/journey.mp4" >"$out/video.json"
ffmpeg -nostdin -v error -xerror -i "$out/journey.mp4" -map 0:v:0 -f null -
python3 - "$out" <<'PY'
import hashlib
import json
from pathlib import Path
import subprocess
import sys

out = Path(sys.argv[1])
stream, = json.loads((out / "video.json").read_text())["streams"]
if stream.get("codec_name") != "h264" or float(stream.get("duration", 0)) < 25:
    raise SystemExit("Missing or truncated guest video")
# Independent cold starts should not fall back to a shared demo seed.
def read_seed(phase):
    values = [line.split("=", 1)[1] for line in (out / phase / f"{phase}.txt").read_text().splitlines()
              if line.startswith("INSTRUMENTATION_RESULT: opening_seed=")]
    if len(values) != 1 or not values[0].isdigit() or not 0 <= int(values[0]) < 2**64:
        raise SystemExit("Missing unsigned opening seed")
    return int(values[0])
if read_seed("journey") == read_seed("unfolded"):
    raise SystemExit("Cold launch repeated the previous seed")
required = {
    "upgrade": {"dominion-saved", "dominion-frontier", "baseline-saved",
                "baseline-atlas", "upgrade-atlas", "upgrade-restored", "upgrade-towns",
                "baseline-frontier", "upgrade-frontier"},
    "journey": {"atlas-opening", "atlas-shuffle", "atlas-crown", "atlas-seed", "atlas-shelf",
                "preview", "valley", "close", "pan", "raised", "annals", "journey-playing",
                "following", "observe", "observe-live", "saved", "favorite-reopened", "towns", "people", "family",
                "town-history", "life-story", "family-trail", "family-loom"},
    "unfolded": {"wide-atlas", "wide-reopened", "wide-following", "wide-annals"},
}
for phase, expected in required.items():
    frames = sorted((out / phase).glob("*.png"))
    missing = expected - {path.stem for path in frames}
    if missing:
        raise SystemExit(f"Missing {phase} screenshots {sorted(missing)}")
    hashes = set()
    for path in frames:
        data = path.read_bytes()
        if not data.startswith(b"\x89PNG\r\n\x1a\n") or not data.endswith(b"IEND\xaeB\x60\x82"):
            raise SystemExit(f"Incomplete PNG {path.name}")
        hashes.add(hashlib.sha256(data).digest())
        subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-xerror", "-i", str(path),
                        "-frames:v", "1", "-f", "null", "-"], check=True)
    if len(hashes) < 2:
        raise SystemExit(f"{phase} capture never changed")
    print(f"{phase} verified {len(frames)} guest screenshots")
PY
echo "AETHERB0X_EMULATOR_PASS api=35 abi=x86_64 upgrade=10-11 journey=portrait reopen=unfolded" |
  tee "$out/result.txt"
