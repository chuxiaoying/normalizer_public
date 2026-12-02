# 冻结基线盲点复采

冻结提交为 `7547444fbc50b9be8a40b26e14b4ea8d2b29cbf8`。以下命令只读取该源码；插桩构建、运行日志和账本均写入调用者选定的输出目录。

```sh
git worktree add --detach ./frozen-7547444 7547444fbc50b9be8a40b26e14b4ea8d2b29cbf8
bash path/to/replay/run.sh ./frozen-7547444 ./coverage-result
```

原环境是 Linux、Rust 1.90.0、Node 24.22.3。需使用与 Rust 同工具链配套的 `llvm-cov` 和 `llvm-profdata`；若未加入 PATH，可设置 `LLVM_TOOLS` 为包含二者的目录。Cargo 支持标准 `CARGO_HOME`、`CARGO_BUILD_JOBS`。未安装前端依赖时，正式 CLI 会按仓库锁文件安装。结果目录必须为空；完成后用 `summarize.sh 冻结工作树 结果目录` 重新计算，不必再运行 E2E。

E2E 返回 1 不一定是采集失败：只要所有预期用例已执行，失败断言的实际触达也计入。汇总校验完整用例数、退出码、覆盖分解和逐点唯一键；未采完整会显式报错。脚本过滤第三方 V8 profile，结构性 Panic 只排除精确映射的位置，详细口径见报告。与旧汇总不同的数值不会强行对齐。
