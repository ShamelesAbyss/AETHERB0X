#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Called between AVD creation and its first boot on the GitHub runner.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${RUNNER_ENVIRONMENT:-}" == github-hosted ]]
config="$HOME/.android/avd/aetherbox-journey.avd/config.ini"
[[ -f "$config" && ! -L "$config" && "$(realpath "$config")" == "$config" ]]
sed -i -E '/^(hw\.lcd\.(width|height|density)|skin\.(name|path|dynamic))[[:space:]]*=/d' "$config"
printf '%s\n' 'hw.lcd.width=864' 'hw.lcd.height=1728' 'hw.lcd.density=320' \
  'skin.name=864x1728' 'skin.path=864x1728' 'skin.dynamic=yes' >>"$config"
