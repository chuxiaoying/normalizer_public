#!/usr/bin/env bash
set -euo pipefail
export PYTHONDONTWRITEBYTECODE=1
if [[ $# -ne 2 ]]; then printf 'Usage: bash summarize.sh FROZEN_CHECKOUT OUTPUT_DIR\n' >&2; exit 2; fi
script=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$1" && pwd)
out=$(cd "$2" && pwd)
if [[ -n "${LLVM_TOOLS:-}" ]]; then export PATH="$LLVM_TOOLS:$PATH"; fi
test -s "$out/e2e.exit" && test -f "$out/v8.done"
shopt -s nullglob
profiles=("$out"/rust/*.profraw)
if [[ ${#profiles[@]} -eq 0 && -n "${NORMALIZER_E2E_CASE:-}" ]]; then
  printf '%s\n' '{"data":[{"files":[]}]}' > "$out/rust.json"
  : > "$out/rust.lcov"
else
  llvm-profdata merge -sparse "${profiles[@]}" -o "$out/rust.profdata"
  llvm-cov export -instr-profile="$out/rust.profdata" "$out/target/debug/normalizer-normalized" > "$out/rust.json"
  llvm-cov export -format=lcov -instr-profile="$out/rust.profdata" "$out/target/debug/normalizer-normalized" > "$out/rust.lcov"
fi
python3 "$script/ledger.py" "$root" "$out"
python3 "$script/report.py" "$out"
