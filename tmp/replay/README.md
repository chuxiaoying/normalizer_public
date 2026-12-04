# 最终基线 E2E 盲点复采

在云端或本机都可执行，输入是待测独立 Git worktree、确定的代码提交、空的结果目录，以及可选的最终断点账本 TSV。先拿到最终代码 SHA 再只跑一次正式 E2E：

```sh
git worktree add --detach ./frozen-normalizer "$SHA"
bash path/to/replay/run.sh ./frozen-normalizer "$SHA" ./coverage-result [BREAKPOINT_TSV]
```

全量复采可通过 `NORMALIZER_REPLAY_SHARDS=8` 在同一轮执行中分片。可再用 `NORMALIZER_REPLAY_TIMINGS=/path/to/previous/e2e.tap` 按上一轮用例耗时均衡分配。分片使用原用例入口和断言，结束后按注册顺序合并 TAP 并校验全部用例各运行一次。各片原日志和耗时保存在结果目录。

默认账本是目标代码提交中的 `tmp/断点账本.tsv`。文件可另传，但需提供相同格式的 `baseline,class,category,path,line,column,disposition`（实际以制表符分隔）；列出的基线必须在目标 Git 历史可读。逐点对齐接受工作树与锚点基线间未经 Git diff 改写的源码行；旧坐标不精确、类别不匹配、或未标记 `governed` 的点不排除。复核表标注每个映射结果。条件式 assert/unwrap 调用本身及其正常路径不排；若已治理的断言有独立字符串字面量作为失败消息，只排消息位置，不排判断。采用 `UNREACHABLE`、`NOT_SUPPORT`、`CAPACITY`、`UNEXPECTED` 四类分类报告。已核实的直接 Panic 终止不计入盲点，周边条件与正常分支仍单独核对。

Rust 行计数可用同一行正向或反向的实际分支计数交叉核验，补正凭据写入 `rust-line-branch-witnesses.tsv`。显式校验单一布尔结果的 `normalizer_feedback::expect_condition` 只在已治理锚点和固定返回值严格匹配时排除相反方向。V8 纯终止函数和带该终止的逻辑运算符后半段都要求 AST 与测量区间精确对齐。仅含收束符号的未命中 Rust 行写入 `rust-lexical-residues.tsv`；含有错误回传 `?` 等运行行为的行仍保留。仅含模式、空分支体或宏开头分隔符的行逐项记入 `rust-pattern-residues.tsv`，分支方向照常统计。零行上的 `match` 只有在相同语法范围内存在实际执行计数时才补正，凭据写入 `rust-match-witnesses.tsv`。

先用同一 harness 验证 Java syntax coverage 与正式种子目录计数（不跑测试），然后只启动 `implementation/tools/normalizer test business-examples`。正式命令安装锁定的前端依赖；已满足时直接复用。保留完整原始 `e2e.tap`（固定添加 `NODE_OPTIONS=--test-reporter=tap`），标红账本可由同一报告派生。最终校验实测用例数等于 harness 预计数、退出码一致并无跳过/取消/待办；失败真实触达照计。Linux、Rust 1.90.0、Node 24.22.3 为原环境；需要同工具链 LLVM 工具，可用 `LLVM_TOOLS` 指定目录。支持 Cargo 标准环境变量。

V8 使用每次精确 profile 中更深的区间优先，再合并正计数区间；粗根函数报告只能确认函数触达，不能确认所有块触达。按函数扣除嵌套函数、自重叠归一化后，对原本含触达片段的块扣除触达正区间，仅留下未达残余。对断点边界分割零区间，并且只扣精确单一终止语句内。按区间数和 UTF-16 源码单元两种方式对账，不与 Rust 行/方向相加，也不直接比较旧版 V8 原始块总数。

精确的四类纯终止排除写 `盲点账本.tsv`；保守口径 `盲点账本-仅排不可达.tsv` 将其他三类终止仍计入。两表共用一次运行及同一个分母，把 `panic-exclusions.tsv`、`panic-anchor-audit.tsv`、`panic-obligations.tsv`、`v8-normalization.tsv` 随账保留。输出完整后可用 `summarize.sh FROZEN_CHECKOUT OUTPUT_DIR` 重算，无须再跑正式回归。脚本自检：`python3 selftest.py`。

同一次 TAP 同时生成标红账本，为每个失败的正式用例保留编号、路径、类别和诊断摘要。不把诊断专项或独立运维检查混入正式 E2E 分母。
