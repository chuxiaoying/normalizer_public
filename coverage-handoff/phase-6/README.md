# 六期：数学化简、统一定形与 PERS 结果组装

在 `backup/coverage-fast-check` 上从[总交接说明](../README.md)开始，按 AGENTS 读设计章节原文。只处理本目录分配 TSV 中的 B107 点，其他阶段各自处理。不动 main，不跑全量回归。

本期接一期的 **464 个未处理点**：218 个源码行、246 个分支方向，覆盖下列 17 个完整源码文件的**剩余**工作。一期已有 HIT、REMOVED 和已排除记录留在原处；这里已有一条 `REVIEW` 只是传递待裁决信息，不是已处理。文件边界按未来工作划分，不按既有成果重新计数。

## 负责文件

- `math/src/canonical_order.rs`
- `math/src/case_orientation.rs`
- `math/src/domains/completion.rs`
- `math/src/domains/composite.rs`
- `math/src/normalize/binop_casewhen.rs`
- `math/src/normalize/boolean.rs`
- `math/src/normalize/boolean_domains.rs`
- `math/src/normalize/casewhen.rs`
- `normalizer-engine/src/canonical_names.rs`
- `normalizer-engine/src/formatting/sql/relation_query.rs`
- `normalizer-engine/src/kernel_input/business_entry.rs`
- `normalizer-engine/src/kernel_input/business_event.rs`
- `normalizer-engine/src/kernel_input/member_choice.rs`
- `normalizer-engine/src/kernel_input/source_decimal.rs`
- `normalizer-engine/src/kernel_input/temporal_graph.rs`
- `normalizer-engine/src/kernel_input/tuple_observation.rs`
- `normalizer-engine/src/realtime_state.rs`

## 验收与推送

- 先核对设计和源程序的完整业务语义，再写独立 expected。用种子派生正式 CLI E2E，分别校验实际 LLVM 目标计数及完整断言。命中但断言红时保留正确 expected，明确登记 FAIL；不能用相邻行或外层闭包计数替代目标路径。
- 真正的二道检查只有在证明全部生产者和公开入口均不能触发后才改 `unreachable!`，按总说明单列排除，不当成命中。已文档化的性能诊断用种子和正式派生用例验证真实日志及 PERS 不变。
- 每次成果直接非强制推送共享备份分支，逐点写 `Coverage-Target:`（仓库相对路径、当前行号、冻结 ID）和 `Fast-Check:`。本期结果只写自己的 `results.tsv`。
- `snapshot_line_hint` 只是定位线索；GitHub 尚不能解析历史 B107 源码提交。需要旧源或精确旧分支证明的 `REMAP` 留作待复核，不能仅凭当前行号销账。
