# 构建与运行检查

在仓库根目录执行：

```sh
cargo check --locked --workspace --all-targets --manifest-path implementation/packages/normalizer/Cargo.toml
implementation/tools/normalizer help
python3 -B implementation/tools/architecture/check_boundaries.py
python3 -B implementation/tools/check_links.py
git diff --check
```

检查已暂存的改动时再跑 `git diff --cached --check`。依赖方向由静态架构检查约束，改降解规则时按[三模块开发规范](architecture-three-modules.md#改降解规则时怎么验收)逐项审查 IR。架构指标见[架构健康](architecture-health.md)。

## 统一 E2E 回归

```sh
implementation/tools/normalizer test business-examples
```

安装 Rust 1.90.0 及其 `llvm-tools-preview`、仓库固定版本的 rustfmt、Node.js 24 和 npm。脚本默认从当前 Rust 工具链寻找匹配的 `llvm-cov` 与 `llvm-profdata`，也可指定 `LLVM_TOOLS`。脚本准备前端锁定依赖，默认并行运行 10 片，可用 `NORMALIZER_REPLAY_SHARDS` 调整片数；设置 `NORMALIZER_REPLAY_TIMINGS` 为上一轮的 `e2e.tap` 路径可按历史耗时分配。

统一全量入口在编译生产程序前检查 Rust 格式和禁止单测，分别保留 `rust-format.log` 和 `no-unit-tests.log`。两项通过后，在仓库外的临时目录输出 `标红账本.tsv`、`盲点账本.tsv`、TAP 和覆盖证据。也可通过 `NORMALIZER_E2E_OUTPUT` 指定仓库外的空目录。用 `--case` 定向复现时同样产出这两份账本。详细口径见[test-harness](../../tests/test-harness.md)。

## 本地推送门禁

新克隆后在仓库根目录执行一次。已有自定义 Git hook 时，把仓库中的 `.githooks/pre-push` 接入现有 hook。

```sh
rustup toolchain install 1.90.0 --profile minimal --component llvm-tools-preview
rustup toolchain install "$(cat implementation/tools/rustfmt-version)" --profile minimal --component rustfmt
git config --local core.hooksPath .githooks
```

推送到 `main` 或 `master` 时，hook 在独立检出中用待推提交跑统一准入，发现单测、格式不合规、红例、盲点或采集失败都会阻止推送。GitHub Actions 运行格式、架构依赖和前端交接的静态构建检查。本地 hook 是当前统一准入执行点。

推送其他分支时，hook 单独检查待推提交的 Rust 格式。日常用 `implementation/tools/rust-format` 格式化受 Git 跟踪的 Rust 文件，或用 `implementation/tools/rust-format --check` 只检查。
