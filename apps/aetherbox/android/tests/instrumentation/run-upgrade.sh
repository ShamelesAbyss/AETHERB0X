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
# Dominion still has the historical starter picker. Seed real saves via
# taps and retain this same installation through both replacements.
on_avd install "$tests/dominion.apk"
on_avd install -t "$tests/instrumentation.apk"
bash "$here/run-phase.sh" dominion "$out"
on_avd install -r "$tests/baseline.apk"
bash "$here/run-phase.sh" baseline "$out"
on_avd install -r "$tests/candidate.apk"
bash "$here/run-phase.sh" upgrade "$out"

grep -Fxq 'INSTRUMENTATION_RESULT: player=0.8.0 (9)' "$out/dominion.txt"
grep -Fxq 'INSTRUMENTATION_RESULT: player=0.9.0 (10)' "$out/baseline.txt"
grep -Fxq 'INSTRUMENTATION_RESULT: player=0.10.0 (11)' "$out/upgrade.txt"
field() {
  sed -n "s/^INSTRUMENTATION_RESULT: $2=//p" "$out/$1.txt"
}
for key in legacy saved_tick frontier frontier_tick frontier_census; do
  before="$(field dominion "$key")"
  [[ -n "$before" && "$before" == "$(field baseline "$key")" && "$before" == "$(field upgrade "$key")" ]]
  case "$key" in
    legacy) [[ "$before" =~ ^[0-9a-f]{64}$ ]] ;;
    saved_tick) [[ "$before" =~ ^[1-9][0-9]*$ && "$before" -gt 8 ]] ;;
    frontier) [[ "$before" == 2ac38752f7ec4fb0d817defc3e08c17b4fe01e14f2a0b13b3b56d0deebc1fdc6 ]] ;;
    frontier_tick) [[ "$before" == 8 ]] ;;
    frontier_census) [[ "$before" == "tick=8 people="* ]] ;;
  esac
  echo "Dominion $key preserved through both upgrades: $before"
done
for key in atlas_save atlas_seed atlas_tick atlas_census; do
  before="$(field baseline "$key")"
  [[ -n "$before" && "$before" == "$(field upgrade "$key")" ]]
  case "$key" in
    atlas_save) [[ "$before" == 241795e86b944778ee0c326950fbb1ef1c60cc773c48d6f90983cf3bdb016116 ]] ;;
    atlas_seed) [[ "$before" == 9182 ]] ;;
    atlas_tick) [[ "$before" == 8 ]] ;;
    atlas_census) [[ "$before" == "tick=8 people=21 homes=4 sites=0 towns=4 realms=4 food=113 fields=4 roads=17 caravans=0 ships=0 wars=0 births=0 losses=0 contacts=1 trades=0 declarations=0 armies=0 orders=0 returns=0" ]] ;;
  esac
  echo "Worldforge $key preserved after upgrade: $before"
done
