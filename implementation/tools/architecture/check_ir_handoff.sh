#!/usr/bin/env bash
# Check compiler IR before engine execution, not just final PERS.
set -euo pipefail
root=$(CDPATH= cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)
cd "$root"
cargo test --locked --manifest-path implementation/packages/normalizer/Cargo.toml -p java-frontend --test ir_handoff
node --test tests/architecture/typescript_ir_handoff.test.mjs
