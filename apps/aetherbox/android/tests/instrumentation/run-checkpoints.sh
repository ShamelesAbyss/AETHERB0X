#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Separate manual qualification on the empty API 35 AVD validated by journey.sh.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
source "$here/emulator.sh"
tests="${1:?test APK directory}"
out="${2:?fresh results directory}"
[[ "${AETHERBOX_CHECKPOINT_JOURNEY:-0}" == 1 ]]
[[ "$(on_avd shell getprop ro.build.version.sdk | tr -d '\r')" == 35 ]]
[[ "$(on_avd shell getprop ro.product.cpu.abi | tr -d '\r')" == x86_64 ]]
packages="$(on_avd shell pm list packages | tr -d '\r')"
if grep -Eq '^package:com\.shamelessabyss\.aetherbox(\.tests)?$' <<< "$packages"; then
  echo "Refusing existing game or instrumentation" >&2
  exit 1
fi
mkdir "$out"
on_avd install "$tests/candidate.apk"
on_avd install -t "$tests/instrumentation.apk"
bash "$here/run-phase.sh" checkpoint-save "$out"
fixture="$(sed -n 's/^INSTRUMENTATION_RESULT: fixture=//p' "$out/checkpoint-save.txt")"
[[ "$fixture" =~ ^[0-9a-f-]{36}-[0-9a-f]{64}$ ]]
for phase in checkpoint-hit checkpoint-fallback checkpoint-repaired checkpoint-private checkpoint-resume; do
  on_avd shell am force-stop "$package"
  if on_avd shell pidof "$package" >/dev/null; then
    echo "Previous game process is still running" >&2
    exit 1
  fi
  bash "$here/run-phase.sh" "$phase" "$out" "$fixture"
done
python3 - "$out" <<'PY'
import json
from pathlib import Path
import re
import subprocess
import sys

root = Path(sys.argv[1])
observed = {}
for phase, route in (("save", None), ("hit", "checkpoint"),
                     ("fallback", "replay"), ("repaired", "checkpoint"),
                     ("private", "checkpoint"), ("resume", "private")):
    base = root / ("checkpoint-" + phase)
    rows = dict(re.findall(r"^INSTRUMENTATION_RESULT: (\w+)=(.*)$",
                           base.with_suffix(".txt").read_text(), re.M))
    if rows.get("restore_path") != route or rows["saved_tick"] != "8":
        raise SystemExit(f"Unexpected {phase} route or terminal tick")
    if route and not 0 <= int(rows["load_to_status_ms"]) <= int(rows["load_to_vulkan_ms"]):
        raise SystemExit(f"Invalid {phase} timings")
    private = phase in ("private", "resume")
    raw = rows["private_census" if private else "checkpoint_census"]
    census = dict(field.split("=") for field in raw.split())
    if len(census) < 20 or census["tick"] != ("42" if private else "8") or int(census["towns"]) < 1:
        raise SystemExit(f"Missing live census at {phase}")
    subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-xerror", "-i",
                    str(base.with_suffix(".png")), "-f", "null", "-"], check=True)
    observed[phase] = rows
for key in ("fixture", "checkpoint_census", "private_census"):
    if len({r[key] for r in observed.values() if key in r}) != 1:
        raise SystemExit(f"{key} differs across cold restores")
if len({r["checkpoint_pid"] for r in observed.values()}) != 6:
    raise SystemExit("Expected six separate guest processes")
(root / "checkpoint.json").write_text(json.dumps(observed, indent=2) + "\n")
print("Fresh ABJF passed hit, bad-tag replay, repair and independent private rollover with exact censuses")
PY
