#!/usr/bin/env bash
# 调试路径回归：打开 profile 开关，确认内核确实写出带 SQL 风格路径的事件行。
set -euo pipefail
ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
MANIFEST="$ROOT/packages/normalizer/Cargo.toml"
scratch=$(mktemp -d)
trap 'rm -rf -- "$scratch"' EXIT
project="$scratch/project"; mkdir -p "$project/src"
cat > "$project/src/Entry.java" <<'JAVA'
class Entry {
    static int run(int value) {
        if (value > 0) {
            return value + 1;
        }
        return 0;
    }
}
JAVA
log="$scratch/profile.log"
NORMALIZER_DEBUG_CATEGORIES=kernel_execution.node \
NORMALIZER_PROFILE_LOG="$log" \
  "$ROOT/tools/normalizer" source "$project" 'src/Entry.java#Entry.run' >/dev/null
test -s "$log" || { echo "profile log 为空：调试开关没有产生事件" >&2; exit 1; }
grep -q 'kernel_execution.node' "$log" || { echo "缺少 kernel_execution.node 事件" >&2; exit 1; }
grep -qE 'path=[^ ]+ [<>] ' "$log" || { echo "path 未按 SQL 风格格式化（未走到 format_expr_sql）" >&2; exit 1; }
grep -qE 'path=[^ ]+ [<>] ' "$log" && ! grep -q 'path=Gt {' "$log" || { echo "path 仍是 Rust 调试格式" >&2; exit 1; }
echo "profile log OK: $(grep -c 'kernel_execution.node' "$log") 条事件"
