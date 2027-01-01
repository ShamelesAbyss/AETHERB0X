#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
source "$here/emulator.sh"
tests="${1:?build.sh output directory}"
out="${2:?evidence folder}"
packages="$(on_avd shell pm list packages | tr -d '\r')"
if grep -Eq '^package:com\.shamelessabyss\.aetherbox(\.tests)?$' <<< "$packages"; then
    echo "Use a fresh emulator. Refusing to overwrite an existing game or instrumentation package." >&2
    exit 1
fi
on_avd install "$tests/baseline.apk"
on_avd install -t "$tests/instrumentation.apk"
bash "$here/run-phase.sh" baseline "$out"
# Deliberately keep the package and all app data.
on_avd install -r "$tests/candidate.apk"
bash "$here/run-phase.sh" upgrade "$out"
grep -Fxq 'INSTRUMENTATION_RESULT: player=0.8.0 (9)' "$out/baseline.txt"
grep -Fxq 'INSTRUMENTATION_RESULT: player=0.9.0 (10)' "$out/upgrade.txt"
before="$(sed -n 's/^INSTRUMENTATION_RESULT: legacy=//p' "$out/baseline.txt")"
after="$(sed -n 's/^INSTRUMENTATION_RESULT: legacy=//p' "$out/upgrade.txt")"
[[ "$before" =~ ^[0-9a-f]{64}$ && "$before" == "$after" ]]
echo "Original Three Hearths save preserved across upgrade: $before"
for field in frontier frontier_tick frontier_census; do
  before="$(sed -n "s/^INSTRUMENTATION_RESULT: $field=//p" "$out/baseline.txt")"
  after="$(sed -n "s/^INSTRUMENTATION_RESULT: $field=//p" "$out/upgrade.txt")"
  [[ -n "$before" && "$before" == "$after" ]]
  case "$field" in
    # Exact 64 × 64 Independent Watershed produced by Dominion at tick 8.
    frontier) [[ "$before" == 2ac38752f7ec4fb0d817defc3e08c17b4fe01e14f2a0b13b3b56d0deebc1fdc6 ]] ;;
    frontier_tick) [[ "$before" == 8 ]] ;;
    frontier_census) [[ "$before" == "tick=8 people="* ]] ;;
  esac
  echo "Original Watershed 584 $field preserved across upgrade: $before"
done
