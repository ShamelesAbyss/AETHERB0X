#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
set -euo pipefail
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
for tool in python3 "${CXX:-c++}" cargo; do
  command -v "$tool" >/dev/null || { printf 'FAIL Android New World gate: missing %s\n' "$tool" >&2; exit 2; }
done
python3 "$here/tests/test_jni_new_world.py"
result=$(cargo test --manifest-path "$here/rust/Cargo.toml" --locked --offline \
  --release --lib tests::default_v020_new_world_all_six_presets_save_reopen -- --exact --nocapture)
printf '%s\n' "$result"
if ! grep -Fxq 'AETHERB0X_NEW_WORLD_HOST_PASS presets=6 save_reopen=exact' <<< "$result"; then
  echo 'FAIL Android New World gate: exact native host test did not emit its success marker' >&2
  exit 1
fi
# The historical matrix above is deliberately retained for replay.
cargo test --manifest-path "$here/rust/Cargo.toml" --locked --offline \
  --release --lib forge::tests:: -- --nocapture --test-threads=1
