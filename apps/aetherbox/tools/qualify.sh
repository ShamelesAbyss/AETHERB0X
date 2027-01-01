#!/usr/bin/env bash
# Reproducible release evidence. No installation, network, publication or APK.
set -euo pipefail
export LC_ALL=C CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"

BASE=e35589df9d6f43b42ec987c7b088bde65bf0afd4
usage() {
  cat <<'USAGE'
Usage: qualify.sh --out NEW_DIRECTORY [--vulkan-cli EXECUTABLE]
                  [--cargo-target OUTSIDE_CACHE]
                  [--require-vulkan] [--require-headless-wsi]
                  [--require-headless-ecology-wsi]
                  [--require-android] [--stop-on-failure]
Outputs must be outside the checkout, in a nonexistent directory.
Default runs every independent host gate and reports downstream skips.
--require-vulkan makes an unavailable offscreen backend fatal.
--require-headless-wsi requires real headless acquire/present and resize.
  It says nothing about a live display compositor or physical hardware.
--require-headless-ecology-wsi additionally verifies the native 10,000
  live-actor scene with budgeted updates, not FPS or 10,000 draws per frame.
--require-android makes this run insufficient for release; this script cannot
  build, install, test, or qualify a physical Android target.
--stop-on-failure stops at the first failed gate.
An offscreen pass is not Vulkan WSI, GPU timing, or mobile/device proof.
USAGE
}
out_arg='' native_arg='' target_arg='' require_vk=0 require_headless_wsi=0 require_ecology_wsi=0 require_android=0 stop=0
while (($#)); do
  case "$1" in
    --out|--vulkan-cli|--cargo-target)
      (($# >= 2)) || { usage >&2; exit 2; }
      [[ "$2" != --* ]] || { usage >&2; exit 2; }
      case "$1" in
        --out) out_arg=$2 ;;
        --vulkan-cli) native_arg=$2 ;;
        --cargo-target) target_arg=$2 ;;
      esac
      shift ;;
    --require-vulkan) require_vk=1 ;;
    --require-headless-wsi) require_headless_wsi=1 ;;
    --require-headless-ecology-wsi) require_ecology_wsi=1 ;;
    --require-android) require_android=1 ;;
    --stop-on-failure) stop=1 ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
  esac
  shift
done
[[ -n "$out_arg" ]] || { usage >&2; exit 2; }

for command in git cargo python3 sha256sum realpath cmp diff timeout tee grep mkdir cat rustc find sort xargs wc dirname; do
  command -v "$command" >/dev/null || { printf 'FAIL preflight missing %s\n' "$command" >&2; exit 2; }
done
root=$(git -C "$(dirname -- "${BASH_SOURCE[0]}")" rev-parse --show-toplevel)
root=$(realpath -- "$root")
out=$(realpath -m -- "$out_arg")
if [[ -n "$native_arg" ]]; then native_arg=$(realpath -m -- "$native_arg"); fi
case "$out/" in "$root/"*) echo 'FAIL output is inside the checkout' >&2; exit 2 ;; esac
[[ ! -e "$out" && ! -L "$out" ]] || { echo 'FAIL output path already exists' >&2; exit 2; }
mkdir -- "$out"
mkdir -- "$out/logs" "$out/tmp"
target="$out/cargo-target"
if [[ -n "$target_arg" ]]; then target=$(realpath -m -- "$target_arg"); fi
case "$target/" in "$root/"*) echo 'FAIL cargo cache is inside the checkout' >&2; exit 2 ;; esac
export CARGO_TARGET_DIR="$target" TMPDIR="$out/tmp"
status="$out/gates.tsv"
printf 'gate\tstatus\tqualification_scope\n' > "$status"
failures=0
record() {
  printf '%s\t%s\t%s\n' "$@" | tee -a "$status"
}
pass() { record "$1" PASS "$2"; }
skip() { record "$1" SKIP "$2"; }
fail() {
  record "$1" FAIL "$2"
  failures=$((failures+1))
  if ((stop)); then
    printf 'Stopped; logs and receipts: %s\n' "$out" >&2
    exit 1
  fi
}
run() {
  local name=$1 detail=$2
  shift 2
  if "$@" >"$out/logs/$name.log" 2>&1; then
    pass "$name" "$detail"
    return 0
  else
    local rc=$?
    fail "$name" "$detail; exit=$rc; see logs/$name.log"
    return 1
  fi
}
cd -- "$root"
app="$root/apps/aetherbox"
manifest="$app/Cargo.toml"
{
  printf 'pinned_base=%s\n' "$BASE"
  git rev-parse HEAD
  printf 'cargo_target=%s\n' "$CARGO_TARGET_DIR"
  rustc -Vv
  cargo -V
} > "$out/build-context.txt"

# Verify ancestry without requiring the current local branch HEAD to equal the pin.
# Downstream packaging is limited to the game, its own workflow and published
# documentation. All stock engine, native, Android SDK and tool paths are pinned.
scope=(. ':(exclude)apps/aetherbox' ':(exclude).github/workflows/aetherbox-journey.yml'
       ':(exclude)README.md' ':(exclude)handoff.MD' ':(exclude)CHANGELOG.md'
       ':(exclude)docs/first-light')
if ! git merge-base --is-ancestor "$BASE" HEAD ||
   ! git diff --quiet "$BASE" -- "${scope[@]}" ||
   [[ -n "$(git ls-files --others --exclude-standard -- "${scope[@]}")" ]]; then
  fail exact_engine_base "not a descendant of $BASE or stock paths were touched outside the downstream scope"
  exit 1
fi
pass exact_engine_base 'pinned ancestry and untouched stock paths'
fingerprint_app() {
  git ls-files -z --cached --others --exclude-standard -- apps/aetherbox .github/workflows/aetherbox-journey.yml README.md handoff.MD CHANGELOG.md docs/first-light |
    sort -zu | xargs -0 -r sha256sum
}
fingerprint_app >"$out/app-input-start.sha256"


run android_new_world_host 'production JNI forwarding plus six native V020 create/save/reopen cases; Android UI not exercised' \
  timeout 900 bash "$app/android/tests/qualify_new_world.sh" || :
run rust_check 'application all targets; locked offline' timeout 900 cargo check --manifest-path "$manifest" --locked --offline --release --all-targets || :
run rust_test 'application unit, integration and doc tests; locked offline' timeout 900 cargo test --manifest-path "$manifest" --locked --offline --release || :
run rust_clippy 'application all targets; warnings denied' timeout 900 cargo clippy --manifest-path "$manifest" --locked --offline --release --all-targets -- -D warnings || :

cli="$CARGO_TARGET_DIR/release/aetherbox"
built=0
if run cli_build 'real host process and the two application examples' timeout 900 cargo build   --manifest-path "$manifest" --locked --offline --release --bin aetherbox   --example release_rehearsal --example stress_ethelia; then
  built=1
fi

compare_trees() {
  local l=$1 r=$2
  # Compare all named files (not just a selected example or a summary hash).
  diff -qr -- "$l" "$r" || return
  (cd -- "$l" && find . -type f -print0 | sort -z | xargs -0 -r sha256sum) || return
}
paired_apps() {
  local dir="$out/replay" case side seed name arg
  mkdir -- "$dir" "$dir/a" "$dir/b" || return
  cat > "$dir/semantic-commands.txt" <<'LOG'
0 10 10 forest
0 12 10 rain
2 10 10 ignite
3 10 10 quench
4 15 14 lava
7 9 13 bloom
9 9 13 blight
12 8 6 stone
17 10 15 raise
18 13 11 lower
LOG
  for arg in a b; do
    local sub="$dir/$arg"
    "$cli" "$sub/default.abr" 4507 "$sub/default.png" "$sub/default.abq1" || return
    for case in continents archipelago ring box wasteland custom; do
      for side in 16 32; do
        for seed in 4507 66011; do
          name="$case-$side-$seed"
          "$cli" script "$case" "$side" "$seed" 120 "$dir/semantic-commands.txt"             "$sub/$name.abr" "$sub/$name.png" "$sub/$name.abq1" || return
        done
      done
    done
  done
  # Require 25 cases Ã— 3 concrete artifacts before byte comparison.
  [[ $(find "$dir/a" -maxdepth 1 -type f | wc -l) -eq 75 &&
     $(find "$dir/b" -maxdepth 1 -type f | wc -l) -eq 75 ]] || return 1
  compare_trees "$dir/a" "$dir/b" >"$dir/SHA256SUMS"
}

paired_rehearsal() {
  local runner="$CARGO_TARGET_DIR/release/examples/release_rehearsal"
  timeout 120 "$runner" "$out/rehearsal-a" --audio || return
  timeout 120 "$runner" "$out/rehearsal-b" --audio || return
  local name
  for name in rehearsal.abj1 canonical-state.abr oracle.json oracle.csv outcomes.txt original-offline-audition.wav; do
    [[ -s "$out/rehearsal-a/$name" && -s "$out/rehearsal-b/$name" ]] || return 1
  done
  compare_trees "$out/rehearsal-a" "$out/rehearsal-b" >"$out/rehearsal-SHA256SUMS"
}

if ((built)); then
  run cli_protocol 'actual independent serve process; framed I/O, ORACLE, sound, and save'     timeout 90 python3 -I "$app/tools/verify_app.py" "$cli" || :
  run paired_cli_replay '25 paired case triples; all 75 complete outputs byte-equal with SHA-256'     paired_apps || :
  run paired_release_rehearsal 'real Journal cold reopen plus two full rehearsal bundles'     paired_rehearsal || :
  run ethelia_reference_stress 'aggregate engine reference only; not active in-game actors/FPS'     timeout 900 "$CARGO_TARGET_DIR/release/examples/stress_ethelia" || :
else
  for child in cli_protocol paired_cli_replay paired_release_rehearsal ethelia_reference_stress; do skip "$child" 'app release build unavailable'; done
fi

engine_reconstruction() {
  local crate=$1 demo=$2 report=$3 count=$4 exact_all=$5 exact_one=$6
  local dest="$out/engine-$crate"
  mkdir -- "$dest" "$dest/temp-a" "$dest/temp-b" || return
  local run
  for run in a b; do
    TMPDIR="$dest/temp-$run" timeout 900 cargo run --manifest-path "$root/engine/$crate/Cargo.toml"       --locked --offline --release --example "$demo" -- "$dest/$run" || return
  done
  # Upstream demos compare all generated payloads internally, then delete
  # their temporary bundles. Here compare complete artifact-digest manifests
  # across two separate invocations. Prometheus wall timings alone vary.
  python3 -I - "$dest" "$report" "$count" "$exact_all" "$exact_one" <<'PY'
import json, pathlib, re, sys
p=pathlib.Path(sys.argv[1])
report,count,all_key,one_key=sys.argv[2:]
def manifest(run):
    data=json.loads((p/run/report).read_text())
    assert data.get(all_key) is True, (run,data)
    if all_key == "all_artifacts_bit_exact":
        assert all(data.get(k) is True for k in ("argus_walk_pin_pass","argus_world_probe_pass",
            "argus_lighting_parity_exact","argus_ecology_idempotent","argus_ai_reacted")), data
    rows=data["artifacts"]
    assert len(rows)==int(count) and len({x["artifact"] for x in rows})==int(count), rows
    normalized=[]
    for row in rows:
        assert row.get(one_key) is True and row["bytes"] > 0 and re.fullmatch(r"[0-9a-f]{64}", row["sha256"]), row
        row=dict(row)
        row.pop("run_a_ms",None)
        normalized.append(row)
    data["artifacts"]=normalized
    return data
a,b=manifest("a"),manifest("b")
assert a==b, (a,b)
(p/"artifact-digests.json").write_text(json.dumps(a,indent=2,sort_keys=True)+"\n")
PY
}

run prometheus_reconstruction 'stock SONORA/MORPHOS reconstruction; internal bit-exact and external sha manifest parity'   engine_reconstruction eidolith-prometheus demo_e_reconstruction_test reconstruction_report.json 7 all_artifacts_bit_exact bit_exact_match || :
run ethelia_reconstruction 'stock biodiverse/brain/audio reference; internal bit-exact and external sha manifest parity'   engine_reconstruction eidolith-ethelia demo_reconstruct_ethelia ethelia_reconstruction_report.json 12 all_bit_exact bit_exact || :

vulkan_unavailable() {
  if ((require_vk)); then fail vulkan_offscreen "$1"; else skip vulkan_offscreen "$1"; fi
}
if [[ -z "$native_arg" ]]; then
  vulkan_unavailable 'no native executable supplied; use --vulkan-cli'
elif ((!built)); then
  vulkan_unavailable 'app release executable did not build'
else
  native=$(realpath -m -- "$native_arg")
  if [[ ! -f "$native" || ! -x "$native" ]]; then
    vulkan_unavailable 'specified native executable unavailable'
  elif timeout 90 "$native" --studio-proof "$cli" "$out/studio-offscreen.ppm" 4507        >"$out/logs/vulkan_offscreen.log" 2>&1; then
    if [[ -s "$out/studio-offscreen.ppm" ]] &&
       grep -Eq 'texture_delta_px=[1-9][0-9]*' "$out/logs/vulkan_offscreen.log"; then
      (cd -- "$out" && sha256sum studio-offscreen.ppm > studio-offscreen.SHA256)
      pass vulkan_offscreen 'actual procedural texture and offscreen readback only; not WSI/panel'
    else
      fail vulkan_offscreen 'native exit 0 without proof image/texture receipt'
    fi
  else
    rc=$?
    if [[ $rc == 77 ]]; then vulkan_unavailable 'native reported no compatible backend (77)'
    else fail vulkan_offscreen "driver/proof failure exit=$rc; see logs/vulkan_offscreen.log"; fi
  fi
fi
if ((require_headless_wsi)); then
  if [[ -z "$native_arg" || ! -x "$native_arg" ]] || ((!built)); then
    fail headless_swapchain 'native proof program and app must be available'
  elif timeout 90 env -u DISPLAY -u WAYLAND_DISPLAY "$native_arg" --headless-wsi "$cli" 4507 continents       >"$out/logs/headless_swapchain.log" 2>&1; then
    if grep -Eq '^AETHERB0X_HEADLESS_WSI_PASS accepted=[1-9][0-9]* generations=2 recreated_extent=yes source_changes=[1-9][0-9]* same_extent_source_changes=[1-9][0-9]* display=none android=unmeasured panel=unmeasured$' "$out/logs/headless_swapchain.log"; then
      pass headless_swapchain 'real acquire/blit/present and recreated extent via a headless Vulkan surface only'
    else
      fail headless_swapchain 'native exit zero without complete resize/present/readback receipt'
    fi
  else
    rc=$?
    fail headless_swapchain "proof unavailable or failed (exit $rc); see logs/headless_swapchain.log"
  fi
else
  skip headless_swapchain 'separate opt-in proof; use --require-headless-wsi'
fi

if ((require_ecology_wsi)); then
  if [[ -z "$native_arg" || ! -x "$native_arg" ]] || ((!built)); then
    fail ecology_headless_present 'native proof program and app must be available'
  elif timeout 90 env -u DISPLAY -u WAYLAND_DISPLAY "$native_arg" --headless-ecology-wsi "$cli" 4507 box       >"$out/logs/ecology_headless_present.log" 2>&1; then
    if grep -Eq '^AETHERB0X_HEADLESS_ECOLOGY_WSI_PASS admitted=10000 alive_each=10000 accepted_ticks=8 advanced_sum=[1-9][0-9]* display=none android=unmeasured panel=unmeasured$' "$out/logs/ecology_headless_present.log" &&
       grep -Eq '^AETHERB0X_HEADLESS_WSI_PASS accepted=8 generations=2 recreated_extent=yes ' "$out/logs/ecology_headless_present.log"; then
      pass ecology_headless_present '10,000 admitted/live across eight presents; actor scheduler remains bounded'
    else
      fail ecology_headless_present 'native exit zero without ecology or resize receipt'
    fi
  else
    rc=$?
    fail ecology_headless_present "proof unavailable or failed (exit $rc); see logs/ecology_headless_present.log"
  fi
else
  skip ecology_headless_present 'separate opt-in proof; use --require-headless-ecology-wsi'
fi

if fingerprint_app >"$out/app-input-end.sha256" &&
   cmp -s -- "$out/app-input-start.sha256" "$out/app-input-end.sha256" &&
   git diff --quiet "$BASE" -- "${scope[@]}"; then
  pass source_stability 'app inputs byte-identical at start/end, stock still untouched'
else
  fail source_stability 'checkout changed during qualification; re-run on the final inputs'
fi
skip window_swapchain 'not attempted; offscreen proof is not WSI or presentation'
if ((require_android)); then
  fail android_physical 'not attempted; requires packaged APK and actual device installation/playthrough'
else
  skip android_physical 'not attempted; desktop checks do not qualify Android or physical devices'
fi
printf 'Gate failures: %s. Receipts and logs: %s\n' "$failures" "$out"
((failures == 0))
