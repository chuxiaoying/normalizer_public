#!/usr/bin/env bash
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1

usage() {
  cat <<'EOF'
Usage: bash run.sh FROZEN_CHECKOUT EXPECTED_SHA EMPTY_OUTPUT_DIR [BREAKPOINT_TSV]
Run with Rust 1.90.0, matching llvm-profdata/llvm-cov, Node 24.22.3, npm,
Git and Python 3 available on PATH. An optional LLVM_TOOLS directory
overrides PATH for llvm-profdata and llvm-cov. CARGO_HOME is honored.
EOF
}
if [[ $# -lt 3 || $# -gt 4 ]]; then usage >&2; exit 2; fi
script=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$1" && pwd)
mkdir -p "$3"
out=$(cd "$3" && pwd)
baseline=$(git -C "$root" rev-parse --verify "$2^{commit}")
ledger=${4:-"$root/tmp/断点账本.tsv"}
timings="${NORMALIZER_REPLAY_TIMINGS:-}"
if [[ -n "$timings" && "$timings" != /* ]]; then timings="$PWD/$timings"; fi
[[ "$ledger" = /* ]] || ledger="$PWD/$ledger"
test -r "$ledger"
if [[ "$(git -C "$root" rev-parse HEAD)" != "$baseline" ]]; then
  printf 'Expected baseline %s\n' "$baseline" >&2; exit 2
fi
git -C "$root" diff --exit-code HEAD --
if [[ -n "$(find "$out" -mindepth 1 -maxdepth 1 -print -quit)" ]]; then
  printf 'Output directory must start empty: %s\n' "$out" >&2; exit 2
fi
if [[ -n "${LLVM_TOOLS:-}" ]]; then export PATH="$LLVM_TOOLS:$PATH"; fi
for bin in cargo rustc llvm-profdata llvm-cov node python3; do command -v "$bin" >/dev/null; done
if [[ "$(rustc --version)" != "rustc 1.90.0 "* ]]; then
  printf 'The original Rust release is 1.90.0\n' >&2; exit 2
fi
mkdir -p "$out"/{rust,v8}
if [[ $# == 4 ]]; then
  cp "$ledger" "$out/final-breakpoints.tsv"
else
  git -C "$root" show "$baseline:tmp/断点账本.tsv" > "$out/final-breakpoints.tsv"
fi
printf "%s\n" "$baseline" > "$out/expected-sha.txt"
{ printf '%s\n' "$baseline"; rustc -vV; llvm-cov --version; node -v; } > "$out/baseline.txt"
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
(
  unset LLVM_PROFILE_FILE NODE_V8_COVERAGE RUSTFLAGS
  cd "$script/source-scan"
  CARGO_TARGET_DIR="$out/scan-target" cargo build --locked
) > "$out/scan-build.log" 2>&1
cd "$root"
if [[ ! -f implementation/tools/frontend/node_modules/yaml/dist/index.js || ! -f implementation/tools/frontend/node_modules/typescript/lib/typescript.js || ! -f implementation/tools/frontend/node_modules/ajv/dist/2020.js ]]; then
  npm --prefix implementation/tools/frontend ci --prefer-offline --ignore-scripts --no-audit --no-fund --include=dev > "$out/dependencies.log" 2>&1
fi
shards="${NORMALIZER_REPLAY_SHARDS:-1}"
if [[ ! "$shards" =~ ^[1-9][0-9]*$ ]]; then
  printf '%s\n' 'NORMALIZER_REPLAY_SHARDS must be a positive integer' >&2
  exit 2
fi
if [[ "$shards" == 1 ]]; then
  node "$script/count-cases.mjs" "$root" > "$out/expected-cases.json"
else
  node "$script/count-cases.mjs" "$root" --titles > "$out/expected-cases.json"
fi
git ls-files -z 'implementation/packages/normalizer/crates/*/src/**/*.rs' \
  'implementation/packages/normalizer/crates/*/src/*.rs' |
  xargs -0 "$out/scan-target/debug/coverage-source-scan" > "$out/panic-spans.tsv"
export CARGO_TARGET_DIR="$out/target" RUSTC_BOOTSTRAP=1
export RUSTFLAGS='-C instrument-coverage -Z coverage-options=branch'
(
  unset LLVM_PROFILE_FILE NODE_V8_COVERAGE
  cargo build --locked --manifest-path implementation/packages/normalizer/Cargo.toml \
    -p pipeline --bin normalizer-normalized
) > "$out/build.log" 2>&1
python3 "$script/collect_v8.py" "$root" "$out" > "$out/v8-collect.log" 2>&1 &
collector=$!
trap 'kill "$collector" 2>/dev/null || :' EXIT
rc=0
if [[ "$shards" == 1 ]]; then
  NODE_OPTIONS="${NODE_OPTIONS:+$NODE_OPTIONS }--test-reporter=tap" \
    LLVM_PROFILE_FILE="$out/rust/%4m.profraw" NODE_V8_COVERAGE="$out/v8" \
    implementation/tools/normalizer test business-examples > "$out/e2e.tap" 2>&1 || rc=$?
else
  shard_args=("$root" "$out" "$out/expected-cases.json" "$shards")
  if [[ -n "$timings" ]]; then shard_args+=("$timings"); fi
  LLVM_PROFILE_FILE="$out/rust/%16m.profraw" NODE_V8_COVERAGE="$out/v8" \
    python3 "$script/shards.py" "${shard_args[@]}" \
    > "$out/e2e.tap" 2> "$out/shards-summary.log" || rc=$?
fi
printf '%s\n' "$rc" > "$out/e2e.exit"
wait "$collector"
# The official command installs its locked JS dependencies if necessary.
git ls-files -z 'implementation/tools/*.mjs' 'implementation/tools/**/*.mjs' |
  xargs -0 node "$script/js_panic.cjs" > "$out/js-panic-spans.tsv"
node "$script/reds.mjs" "$root" "$out" &
red_report=$!
bash "$script/summarize.sh" "$root" "$out"
wait "$red_report"
git diff --exit-code HEAD --
