#!/usr/bin/env bash
set -euo pipefail
root=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)
cd "$root"

# Check that the Rust frontend builds against the shared IR and that the
# JavaScript lowering adapters parse. Execution contracts are covered by E2E.
cargo check --locked --manifest-path implementation/packages/normalizer/Cargo.toml -p java-frontend
while IFS= read -r -d '' module; do
    node --check "$module"
done < <(git ls-files -z 'implementation/tools/frontend/*.mjs' 'implementation/tools/scenarios/*.mjs')
