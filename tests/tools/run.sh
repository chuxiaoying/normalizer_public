#!/usr/bin/env bash
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1

script=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$script/../.." && pwd -P)
baseline=$(git -C "$root" rev-parse HEAD)
python3 "$script/breakpoint_match.py" "$root" "$script/active-breakpoints.tsv"
timings="${NORMALIZER_REPLAY_TIMINGS:-}"
if [[ -n "$timings" && "$timings" != /* ]]; then timings="$PWD/$timings"; fi
if [[ -n "${NORMALIZER_E2E_OUTPUT:-}" ]]; then
  mkdir -p "$NORMALIZER_E2E_OUTPUT"
  out=$(cd "$NORMALIZER_E2E_OUTPUT" && pwd -P)
else
  out=$(mktemp -d "${TMPDIR:-/tmp}/normalizer-e2e.XXXXXX")
  out=$(cd "$out" && pwd -P)
fi
if [[ "$out" == "$root" || "$out" == "$root/"* || -n "$(find "$out" -mindepth 1 -maxdepth 1 -print -quit)" ]]; then
  printf '%s\n' '回归输出须使用仓库外的空目录。' >&2
  exit 2
fi
printf 'E2E 临时账本目录 %s\n' "$out"
if [[ -n "${LLVM_TOOLS:-}" ]]; then
  export PATH="$LLVM_TOOLS:$PATH"
else
  llvm_tools="$(rustc --print sysroot)/lib/rustlib/$(rustc -vV | awk '/^host:/ {print $2}')/bin"
  export PATH="$llvm_tools:$PATH"
fi
for bin in cargo rustc llvm-profdata llvm-cov node python3; do command -v "$bin" >/dev/null; done
if [[ "$(rustc --version)" != "rustc 1.90.0 "* ]]; then
  printf 'The original Rust release is 1.90.0\n' >&2; exit 2
fi
mkdir -p "$out"/{rust,v8}
cd "$root"
if [[ -n "$(git ls-files --others --exclude-standard -- implementation tests design usage)" ]]; then
  printf '%s\n' '请先暂存新的生产或测试源码，以便完整采集。' >&2
  exit 2
fi
git diff --binary HEAD -- > "$out/source.diff"
if [[ -z "${NORMALIZER_E2E_CASE:-}" ]]; then
  if ! "$root/implementation/tools/rust-format" --check > "$out/rust-format.log" 2>&1; then
    cat "$out/rust-format.log" >&2
    printf '统一准入未通过格式检查。日志 %s\n' "$out/rust-format.log" >&2
    exit 1
  fi
  cat "$out/rust-format.log"
fi
cp "$script/active-breakpoints.tsv" "$out/final-breakpoints.tsv"
printf '%s\n' "$baseline" > "$out/expected-sha.txt"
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
if [[ -z "${NORMALIZER_E2E_CASE:-}" ]]; then
  if ! node "$script/no-unit-tests.mjs" "$out/scan-target/debug/coverage-source-scan" > "$out/no-unit-tests.log" 2>&1; then
    cat "$out/no-unit-tests.log" >&2
    printf '统一准入未通过禁止单测检查。日志 %s\n' "$out/no-unit-tests.log" >&2
    exit 1
  fi
  cat "$out/no-unit-tests.log"
fi
shards="${NORMALIZER_REPLAY_SHARDS:-10}"
if [[ ! "$shards" =~ ^[1-9][0-9]*$ ]]; then
  printf '%s\n' 'NORMALIZER_REPLAY_SHARDS must be a positive integer' >&2
  exit 2
fi
if [[ -n "${NORMALIZER_E2E_CASE:-}" ]]; then shards=1; fi
workers="${NORMALIZER_REPLAY_WORKERS:-$shards}"
if [[ -n "${NORMALIZER_E2E_CASE:-}" ]]; then workers=1; fi
if [[ ! "$workers" =~ ^[1-9][0-9]*$ ]] || (( workers > shards )); then
  printf '%s\n' 'NORMALIZER_REPLAY_WORKERS must be between 1 and the shard count' >&2
  exit 2
fi
export NORMALIZER_REPLAY_WORKERS="$workers"
node "$script/count-cases.mjs" "$root" > "$out/expected-cases.json"
git ls-files -z 'implementation/packages/normalizer/crates/*/src/**/*.rs' \
  'implementation/packages/normalizer/crates/*/src/*.rs' |
  xargs -0 "$out/scan-target/debug/coverage-source-scan" > "$out/panic-spans.tsv"
export CARGO_TARGET_DIR="$out/target" RUSTC_BOOTSTRAP=1
export RUSTFLAGS='-C instrument-coverage -Z coverage-options=branch'
(
  unset NODE_V8_COVERAGE
  export LLVM_PROFILE_FILE="$out/build-%4m.profraw"
  cargo build --locked --manifest-path implementation/packages/normalizer/Cargo.toml \
    -p pipeline --bin normalizer-normalized
) > "$out/build.log" 2>&1
python3 "$script/collect_v8.py" "$root" "$out" > "$out/v8-collect.log" 2>&1 &
collector=$!
trap 'kill "$collector" 2>/dev/null || :' EXIT
rc=0
shard_args=("$root" "$out" "$out/expected-cases.json" "$shards")
if [[ -n "$timings" ]]; then shard_args+=("$timings"); fi
LLVM_PROFILE_FILE="$out/rust/%16m.profraw" NODE_V8_COVERAGE="$out/v8" \
  python3 "$script/shards.py" "${shard_args[@]}" \
  > "$out/e2e.tap" 2> "$out/shards-summary.log" || rc=$?
printf '%s\n' "$rc" > "$out/e2e.exit"
wait "$collector"
# The shard runner writes aggregate TAP only after it has verified every case.
if [[ ! -s "$out/e2e.tap" ]]; then
  cat "$out/shards-summary.log" >&2
  printf '回归未生成完整结果，不生成测控账本。证据目录 %s\n' "$out" >&2
  exit 2
fi
git ls-files -z 'implementation/tools/*.mjs' 'implementation/tools/**/*.mjs' |
  xargs -0 node "$script/js_panic.cjs" > "$out/js-panic-spans.tsv"

node "$script/reds.mjs" "$root" "$out" &
red_report=$!
coverage_status=0
red_status=0
bash "$script/summarize.sh" "$root" "$out" || coverage_status=$?
wait "$red_report" || red_status=$?
if (( coverage_status != 0 || red_status != 0 )); then
  printf '测控证据生成失败（覆盖=%s，红例=%s），不出验收结论。证据目录 %s\n' \
    "$coverage_status" "$red_status" "$out" >&2
  exit 2
fi
test "$baseline" = "$(git rev-parse HEAD)"
git diff --binary HEAD -- | cmp "$out/source.diff" -
python3 - "$out" "${NORMALIZER_E2E_CASE:-}" <<'PYTHON'
import csv, sys
from pathlib import Path
out = Path(sys.argv[1])
def count(name):
    with (out / name).open() as ledger:
        return sum(1 for _ in csv.DictReader(ledger, delimiter='\t'))
red = count('标红账本.tsv')
blind = count('盲点账本.tsv')
with (out / 'not-in-measurement.tsv').open() as ledger:
    unmeasured = sum(row['scope'] != 'rust-declarations-not-mapped'
                     for row in csv.DictReader(ledger, delimiter='\t'))
focus = bool(sys.argv[2])
print(f'E2E {"定向" if focus else "全量"}验收：红例 {red}，盲点 {blind}，未测量运行时文件 {unmeasured}。证据目录 {out}')
sys.exit(int(red > 0 or (not focus and (blind > 0 or unmeasured > 0))))
PYTHON
