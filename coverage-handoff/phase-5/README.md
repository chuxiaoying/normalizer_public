# 五期：Java 准入与语句降解

从二期移交 **414 个尚未销账的 B107 冻结点**（148 行、266 个分支方向）。移交时二期剩 809 点，五期取得 51.2%，二期保留 395 点。五期没有继承已完成记录，可独立开工。

- [Java 准入](java-admission.tsv)：293 点。
- [Java 语句降解](java-statement-lowering.tsv)：121 点。
- [五期结果](results.tsv)：新证据只登记在此。

| 源码（相对于 `implementation/packages/normalizer/crates/`） | 行 | 分支方向 | 合计 |
| --- | ---: | ---: | ---: |
| `java-frontend/src/admission.rs` | 42 | 89 | 131 |
| `java-frontend/src/admission/affine_recursion.rs` | 7 | 12 | 19 |
| `java-frontend/src/admission/entry_binding.rs` | 5 | 11 | 16 |
| `java-frontend/src/admission/external_polling.rs` | 1 | 1 | 2 |
| `java-frontend/src/admission/fixed_for.rs` | 20 | 25 | 45 |
| `java-frontend/src/admission/generic_product.rs` | 3 | 19 | 22 |
| `java-frontend/src/admission/source_ports.rs` | 0 | 3 | 3 |
| `java-frontend/src/admission/static_types.rs` | 20 | 35 | 55 |
| `java-frontend/src/lower_to_ir/emit/statement_to_ir.rs` | 50 | 71 | 121 |
| 合计 | 148 | 266 | 414 |

以这九个源码文件作为后续独占范围。二期留存这些文件已经销账的历史 ID，不再改这些文件或重复销账。表达式降解、其他 Java 文件、解析器、数学和 CLI 仍属二期既有范围；一期、三期、四期不变。需要跨文件改动或共用测试文件时先协调，不把跨期命中重复记账。

## 怎么接手

1. 从同一 `backup/coverage-fast-check` 同步，按 [仓库指引](../../AGENTS.md) 加载九章原文，按 [总交接](../README.md) 核实冻结编号、当前源码位置和具体分支方向。
2. 可达路径用正式种子派生 CLI 用例和独立完整 PERS 或合法拒绝；仅运行相关用例，不跑全量。证实命中而断言红的用例原样记录，不为变绿改实现。**判归宿时先设计合法性、后可达性**：设计违例（含章内主张）的功能按设计删除，连同只服务它的旁路与测试，并引用章节；功能合法、仅分支结构性不可达的二道防御，用 `unreachable!()` 或删除分支，用源码证明与定向前后对照核验，单列排除。`unreachable!()` 只接受结构性永假（类型、构造器/私有字段、同一函数先检后用、更早上游对本入口全覆盖的同条件拒绝），"没测到"不算。保留真正的准入拒绝。
3. 每个点或同一用例自然命中的一组做普通快进提交，写逐点 `Coverage-Target:`，回读后以 414 个初始分配点和调整后分母分别汇报。不强推，不碰主干，只写五期的结果表。

起步可先核 `statement_to_ir.rs` 的零轮循环更新检查（B107 `1456:1:3`）和已在准入拒绝的非文本直接模式（B107 `1303:0:0`）。两项仍在五期待办；交接未把候选计作完成，也没有提交候选改动。移交不更动生产代码、用例或历史结果。
