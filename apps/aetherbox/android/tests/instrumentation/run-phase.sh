#!/usr/bin/env bash
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd -P)"
source "$here/emulator.sh"
phase="${1:?phase}"
out="${2:?evidence folder}"
extra=()
case "$phase" in
  dominion|baseline|upgrade|journey|unfolded|everbloom|checkpoint-save) ;;
  checkpoint-hit|checkpoint-fallback|checkpoint-repaired|checkpoint-private|checkpoint-resume)
    [[ "${3:-}" =~ ^[0-9a-f-]{36}-[0-9a-f]{64}$ ]] || exit 2
    extra=(-e fixture "$3") ;;
  *) exit 2 ;;
esac
mkdir -p "$out"
log="$out/$phase.txt"
on_avd shell am instrument -w -r -e phase "$phase" "${extra[@]}" "$package.tests/.PlayerJourney" |
  tee "$log" |
  while IFS= read -r line; do
    line="${line%$'\r'}"
    printf '%s\n' "$line"
    if [[ "$line" =~ ^INSTRUMENTATION_STATUS:\ shot=([a-z0-9-]+)$ ]]; then
      file="$out/${BASH_REMATCH[1]}.png"
      on_avd exec-out screencap -p </dev/null > "$file"
      [[ -s "$file" ]]
    fi
  done
sed -i 's/\r$//' "$log"
grep -Fq "OMNI_PASS $phase" "$log"
grep -Fxq 'INSTRUMENTATION_CODE: -1' "$log"
