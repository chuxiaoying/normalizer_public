# 构建与运行检查

在仓库根目录执行：

```sh
cargo check --locked --workspace --all-targets --manifest-path implementation/packages/normalizer/Cargo.toml
implementation/tools/normalizer help
python3 -B implementation/tools/architecture/check_boundaries.py
python3 -B implementation/tools/docs/check_links.py
git diff --check
```

检查已暂存的改动时再跑 `git diff --cached --check`。架构指标及报告的判读见[架构健康](architecture-health.md)。用[入门示例](../../usage/getting-started.md)验真 CLI 用法；完整行为验收和定向复现命令集中在[测试区](../../tests/README.md)。

## 三模块架构门禁

从仓库根目录运行。首次跑 TypeScript 检查需要 Node.js 24 及锁定依赖：

```sh
npm --prefix implementation/tools/frontend ci --ignore-scripts --no-audit --no-fund
python3 -B implementation/tools/architecture/check_boundaries.py
bash implementation/tools/architecture/check_ir_handoff.sh
```

GitHub Actions 的 `rustfmt` 检查在 push 和 PR 上运行两道架构门禁。前者核对依赖方向，后者检查前端实际产生的 IR，不启动符号执行引擎。这不是业务回归或覆盖率入口；适用的改动和评审要求见[三模块开发规范](architecture-three-modules.md#改降解规则时怎么验收)。

## Rust 格式门禁

新克隆后在仓库根目录执行一次（已有自定义 Git hooks 时，先把
`.githooks/pre-push` 接入现有 hook，再启用，不要覆盖已有检查）：

```sh
rustup toolchain install "$(cat implementation/tools/rustfmt-version)" --profile minimal --component rustfmt
git config --local core.hooksPath .githooks
```

日常运行 `implementation/tools/rust-format` 统一格式化所有受 Git 跟踪的 `.rs`；
新文件先执行 `git add <文件>`，格式化后重新暂存。只检查用
`implementation/tools/rust-format --check`。工具链版本和风格配置随仓库保存，
不受本机默认 Rust 工具链影响。

`git push` 前，hook 用固定版本的 rustfmt 检查每个待推送引用指向的提交中全部 Rust 文件。
它不读取未提交的文件，也不会修改工作区。检查失败时，格式化、提交修正后再推。
GitHub Actions 在 push 和 PR 上也运行格式与架构检查。要在仓库设置中阻止未通过即合入，应将现有的 `rustfmt` 检查设为主干必过；工作流文件本身不设置主干保护。

## 采集实际覆盖

先准备与 `rustc` 自带 LLVM 兼容的 `llvm-profdata` 和 `llvm-cov`（见 `rustc -vV`），确认二者在 PATH。以下在子 Shell 中采集，隔离临时构建、Rust 原始 profile 和 Node V8 报告；任一步失败则停止，不使用部分结果。

```sh
(
  set -e
  command -v llvm-profdata >/dev/null
  command -v llvm-cov >/dev/null
  evidence=$(mktemp -d)
  mkdir "$evidence/rust" "$evidence/v8"
  export CARGO_TARGET_DIR="$evidence/target"
  export RUSTFLAGS="-C instrument-coverage"
  export LLVM_PROFILE_FILE="$evidence/rust/%m-%p.profraw"
  export NODE_V8_COVERAGE="$evidence/v8"
  implementation/tools/normalizer test business-examples
  llvm-profdata merge -sparse "$evidence"/rust/*.profraw -o "$evidence/rust.profdata"
  llvm-cov export -instr-profile="$evidence/rust.profdata" \
    "$CARGO_TARGET_DIR/debug/normalizer-normalized" > "$evidence/rust.json"
  printf '覆盖结果：%s\n' "$evidence"
)
```

命令保存的是完整正式回归产生的原始覆盖证据。需要同时采集 Rust 分支计数时，选用支持 `-Z coverage-options=branch` 的固定工具链及其匹配的 LLVM 工具，并在上述采集过程中将 `RUSTFLAGS` 改为 `-C instrument-coverage -Z coverage-options=branch`。用导出的 `totals.branches.count` 核对分支确实插桩；分母为零表示本次未测到分支，不能用行或区域命中替代。对比两轮覆盖时记录实际工具链、插桩选项、提交及正式用例范围。覆盖分母、例外及保留规则见[仓库整理原则](repository-hygiene.md)。
