# 六期：数学化简、统一定形与 PERS 结果组装

在 `backup/coverage-fast-check` 上从[总交接说明](../README.md)开始，按 AGENTS 读设计章节原文。只处理本目录分配 TSV 中的 B107 点，其他阶段各自处理。不动 main，不跑全量回归。

本期接一期的 **464 个未处理点**：218 个源码行、246 个分支方向，覆盖下列 17 个完整源码文件的**剩余**工作。一期已有 HIT、REMOVED 和已排除记录留在原处；这里已有一条 `REVIEW` 已裁决为保留拒绝，等六期补正式用例销账（见下方"怎么接手"第 4 条）。文件边界按未来工作划分，不按既有成果重新计数。

## 交付摘要（第 149 轮）

- **464 个冻结点全部有归宿**：80 HIT（67 个绿、13 个红例命中）、23 REMOVED（二道防御改 `unreachable!`）、361 REVIEW、0 未记录。
- 按负责人"有用例打到就算 done、红绿均可"的口径：**80/464（17.2%）已确认**，另有 7 个全量命中因锚文本歧义/未归因无法安全记账。
- 新增正式用例（Java/TS）：可空状态字段的 null 分区族、闭区间分区（红例）、合取判空、受保护字段比较三元式、向量多臂选择、decimal 预算拒绝、未绑定操作数拒绝、未绑定 decimal 用法等。
- 发现并记录：`casewhen` 展开后的恒假臂（疑似规范化缺陷）、`temporal_graph` 名不副实（成员选择图）、本仓 TS 前端位置与调用方式、源码→IR 对照表。
- 361 个待裁按机制分七类（见"机制挡掉清单"）：适配器先行拒绝 149、零执行未找到形态 93、全局/候选预算 32、前置规则改写 29、类型/命名不可构造 14、比较规范化 4、其他 40。
- 后续：前五类（228 个）适合作为签字例外；零执行 93 与部分其他类需前端能力补齐后重测；7 个锚文本失效点按 REMAP 保留。

## 怎么接手

1. 从最新 `backup/coverage-fast-check` 同步，按[仓库指引](../../AGENTS.md)读完全章正文并保留在上下文。本期直接依据第三章（数学化简）、第八章（统一定形）、第七章（PERS 登场）；第四章的交付准入同样约束断言写法。
2. **先测基线再开工**：把四份账本的 464 点对到当前插桩计数，先得出已命中、未命中、无法定位三组数字，再决定批次。分母以 464 起算；`REMAP` 行按[总交接的账本收口规则](../README.md#怎么用账本)处理，不计入已命中。
3. 建议按文件分批，一批一次插桩构建、只跑本批用例；同主题用例可复用的先做：
   - `math/src/normalize/casewhen.rs`（109 点，占 23%）——CASE 归一，种子 `java-static-case-when`；
   - `normalizer-engine/src/kernel_input/business_entry.rs`（88 点）——入口对象组装，种子 `java-static-object`、`java-name-collision`；
   - `temporal_graph.rs`（57 点）、`boolean.rs`（23 点）、`composite.rs`（19 点）等按剩余点数和耦合度排。
   单文件内先做有现成种子的路径，再做需要新造业务场景的路径。
4. `business_entry.rs:855:0:0` 的同名冲突已裁决：保留 `NORM-BUSINESS-IDENTITY` 拒绝。E 按名字索引，state 与物理表同名时两个来源无法在同一键下唯一表达；按 PERS-04/08 与[已文档化的 output 拒绝](../../implementation/docs/cli-error-codes.md)报缺口，不新增唯一拼写。补一个 `@N.EntryState long bill` + 物理表 `bill` 的正式用例，断言精确诊断、源码定位、不产出 PERS，即可转 `HIT`/`PASS`。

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

## 当前进展与剩余工作

截至第 142 轮，464 个冻结点**全部有了归宿**：80 个 HIT（67 个绿、13 个红例命中）、23 个 REMOVED（前端语义保证的二道防线）、361 个 REVIEW（REMAP 定位不明、控制字符、被前置规则挡掉、前端先行拒绝、类型/命名不成立等）；未记录 0 个。按负责人"有用例打到就算 done、红绿均可"的口径：**80/464（17.2%）已确认**，另有 7 个全量命中无法安全归因（锚文本歧义/未归因）。最新全量基线（Java 3354 例 + TypeScript 636 例）：87 个命中、351 未命中、12 REMAP、10 定位不明、4 无区间；未记账命中 5 个，其中 3 个为锚文本歧义、1 个红例驱动、1 个（`business_entry:205`）尚未归因。注意：此前的基线只跑了 Java 用例，TypeScript 用例从第 101 轮起才纳入采集。

**可复用的做法**（前 23 个 REMOVED 都是这样来的）：

- 先重建插桩内核再探测。改过任何 Rust 代码后必须重跑一次 `cargo +nightly build --locked --target-dir <dir> -m ... -p pipeline --bin normalizer-normalized`，否则行号错位会把命中看成未命中。
- 锚文本唯一才自动定位；`}`、`)`、`return self` 这类通用锚必须手工核当前行。
- 命中要缩到单个用例：按主题 → 子目录 → 单例逐层跑并合并 profile，最后用正式用例确认绿断言；红例只有在预期被独立确认后才记 `FAIL`。
- 每次同步共享分支后重采一次全量覆盖并重扫，能捡回"已被覆盖但没记账"的点。

**已知阻塞簇**（不要再重复试）：

- 可空堆引用的 null 分区：可空 `@N.EntryState` 对象、嵌套静态装配、状态整体改写三种写法都被适配器拒绝；
- SQL UNKNOWN 的 Or 方向：IR 解析器明确拒绝本地关系谓词里的 OR；
- 极端 size/depth 与候选预算：需要 `profile:` 契约或专用预算配置，普通表达式会先被 `NORM-ANALYSIS-INCOMPLETE` 拦住；
- 入口身份/域一致性之外的 carrier 形态：只能由内部 `--project` 传输产生，不是公开入口，不能拿人工 IR 补用例。
- `casewhen` 的复合首臂方向（`find_test` 的 And/Or 分支、`null_boolean_arms` 的单臂分支）：规范化器会先把判空臂归并到前面，复合守卫在到达这些函数前已被改写；用 10 个变体验证过仍不可达，属"被前置规则挡掉"而非"没造对用例"。
- 疑似规范化缺口：相邻闭区间守卫（`value <= 3` / `value >= 4`）+ 显式判空臂会让 `factor_acquired_null_partition` 展开成嵌套 CASE 守卫，其中一条臂 `4 > value AND 3 < value` 恒假却未被裁掉（CF-03/03 章"删不可达臂"）。语义仍等价，是否算缺陷需设计确认；两处判定按待裁登记，未把该输出固化为回归预期。
- `temporal_graph` 的名不副实：模块自述是"独立的成员选择身份与发布图"，处理 `member_choice` 的候选与 fallback，与日期无关。54 个未覆盖点要按"同一成员在多处出现、聚合结果作为选择"的形态构造；普通查询（如 `count distinct ... yield row.memo`）与成员选择 IR（`x = choose from <数组> else <整数|局部变量>`，产出 `CHOOSE(values DEFAULT 0 AS member0 YIELD member0)`）都能走到 `same_support_choice` 入口，但冻结方向还要求"两侧落在同一 definition"或"记录型 fallback"等更特殊的结构。补充两条已确认的边界：
记录型成员选择只能投影字段（`chosen.amount`），返回记录或做引用比较都被适配器拒绝（"member choice record has content but no Java reference identity"）；
每次 `choose` 按绑定独立发布 definition id，内容相同的两次选择也不共享 id，所以 `left == right` 需要"同一 definition 被两处引用"的形态，尚未找到合规写法。
- 向量值选择（`composite::number_vector_choice` / `settled_number_vector_choice`）：入口是 TS 的 `readonly number[]`。本仓的 TS 前端在 `implementation/tools/frontend`，用 `implementation/tools/normalizer module <root> --entry <locator>` 调用；`flag ? [1, 2, 3] : [4, 5]` 这类三元式会执行到 `number_vector_choice`（290 行起）与 `total_number`/`total_guard` 等判定。此前写"本仓没有 TS 前端"是错的，实际是没找到调用方式。
- `completion` 的数组形态（`multi_failure_return`）：函数入口可达（76 次调用），但 `is_return` 的 `[A,B]` 数组形态从未被构造；`closed_return` 的多类分支缺一个"此前守卫已含闭条件"的前置场景。

## 签字例外候选（待负责人确认）

以下簇已有"设计裁决 + 生产者证明"两级证据，但没有签字，暂按待裁/未记录保留，尚未从 464 分母剔除：

| 簇 | 涉及点（约） | 证据 | 建议处置 |
| --- | --- | --- | --- |
| `casewhen` 复合首臂方向（`find_test`/`null_boolean_arms`） | 18 | 规范化器先归并判空臂，10 个变体证明复合守卫到不了这些函数 | 签字例外：被前置规则挡掉 |
| `casewhen` SQL UNKNOWN 块 | 7 | 裁决 1 + Java 适配器拒绝列比较 + 解析器拒绝 OR | 签字例外或删除语义块 |
| `completion` 数组形态 | 3 | 入口 76 次调用无一是 `is_return` 数组形态 | 签字例外：形态未构造 |
| 时间/日期簇（`case_orientation`/`temporal_graph`） | 约 60 | 裁决 4 + Java 行类拒绝 `LocalDate` 字段 + 本仓无 TS 前端 | 签字例外：源码入口不产时间值 |
| 极端 size/depth（`binop_casewhen`） | 6 | 只有巨型红例命中，expected 未复算 | 待裁，非例外 |
| `null` 分区展开的恒假臂 | 2 | 已触发但输出含恒假臂，疑似规范化缺口 | 待裁 |

签字只改变分母口径，不改变"这些分支仍会保留在代码里"的事实；每条都要写复审条件（例如前端支持可空数值/日期后重新评估）。

## 已验证的构造技巧：让守卫保留为 CASE

GPT 提供并被实测验证：让三元式的**分支值读取受保护的可空字段成员**（如 `pair.inner.value`，只能在非空路径读），守卫不会被扁平化成 `AND/OR/NOT` 公式，而是保留为多臂 CASE。配合紧随其后的 `pair.inner == null` 臂，`factor_short_circuit_null_test` 会把该守卫交给 `null_boolean_arms`，从而执行到"非单臂"方向（106:0:1，计数 3）。

```java
if (pair.inner != null &&
    (a ? pair.inner.value > 3 : (b ? pair.inner.value > 7 : flag))) return 1;
if (pair.inner == null) return 2;
return 3;
```

此前把这族方向判为"前置规范化挡掉"是错的；纯布尔参数的三元式才会被化成布尔公式。同类方向（112、155、167、208/209、293/299/304）需要用同一思路重新构造，不能沿用旧结论。

## 源码形态 → IR 表达式（lowering 摘要）

读 `normalizer-ir/src/carrier.rs`（`Node` 枚举）与 `normalizer-engine/src/kernel_execution.rs`（`conditional_value`、`Node::If`）得到的对照，供"造不出形态"时反查：

| 源码形态 | IR / 引擎行为 | 何时保留为 CASE |
| --- | --- | --- |
| Java `if (c) return a; return b;` / 三元式 | `Node::If { cond, then, otherwise }` → `conditional_value` → `choose(cond, yes, no)` → `b::case_when([(cond, yes)], no)`，即**单臂总 CASE** | 总是先成为单臂 CASE；后续化简可能把它化成布尔公式或与相邻 CASE 合并 |
| 嵌套三元 / if 链 | 内层 CASE 作为外层 then 值；数学层会把嵌套 CASE 展平成多臂 CASE（`WHEN a THEN … WHEN b THEN … ELSE …`） | 展平后成为多臂；`null_boolean_arms` 的"非单臂"分支正是这样被触发的 |
| 三元式分支值读取受保护的可空字段（`pair.inner.value`） | 分支值依赖非空路径，布尔化简**不会**把它化成 `AND/OR/NOT`，守卫保留为 CASE | ✅ 这是让守卫保持 CASE 的关键（已验证，106:0:1 计数 3） |
| 合取判空臂（`inner == null && flag`） | 守卫保留为合取；`factor_short_circuit_null_test` 里 `null_boolean_arms` 返回 Some 后，子句检查因 `flag` 失败而 `continue` | ✅ 已验证，161:0:0 与 167 行各计数 2 |
| 纯布尔参数的三元式（`a ? b : c`） | 被布尔化简为 `a AND b OR NOT(a) AND c` 之类的公式 | ❌ 守卫不再是 CASE |
| `as_total_case_when` | 有 fallback 的 CASE 才返回 `Some((arms, fallback))`；无 fallback 或非 CASE 返回 `None`（`?` 直接提前返回） | 需要"带 else 的 CASE" |
| 循环 / 查询 | `first from …`、`count from …` 等由适配器从合规循环/查询降出；手写 IR 的 `first from [0, length)` 需已取得序列 | 与 CASE 无关，但常被混为一谈 |

结论：造"多臂布尔 CASE 守卫"不能靠纯布尔参数嵌套，必须让分支值携带**受保护读取**；造"单臂 CASE"则要保证 then 值是简单值且不被提前合并。

## 待裁清单（第 140 轮，361 点）

464 个冻结点：80 HIT（67 绿 + 13 红）、23 REMOVED、361 REVIEW、0 未记录。按文件分布：

| 文件 | 待裁 | 主要证据类型 |
| --- | --- | --- |
| `casewhen.rs` | 62 | 前置归并、null 恒在右、已取得参数/类型机制（含 SQL UNKNOWN 块 20 点） |
| `business_entry.rs` | 57 | 渲染内部方向、状态路径回退、类型/绑定二道防御 |
| `temporal_graph.rs` | 54 | 成员选择图的未执行路径（同一 definition、记录身份、时间运算） |
| `realtime_state.rs` | 28 | 完成度证明、失败分区、求和差分（手写 IR 与循环均被拒） |
| `business_event.rs` | 21 | 事件扫描（普通入口不经过）、字段写入、异常类型过滤 |
| `boolean.rs` | 20 | 公共项提取、互补判定、区间约束、SQL UNKNOWN 块 |
| `composite.rs` | 17 | 向量选择的守卫方向（规范化顺序/类型挡掉） |
| `relation_query.rs` | 17 | SQL 格式化回退分支（所需聚合形态无合法入口） |
| `canonical_order.rs` | 16 | 特定类/操作/完成度分区方向 |
| `binop_casewhen.rs` | 15 | 大小/深度守卫、候选预算、已取得参数判定 |
| `completion.rs` | 13 | 参数形态过滤、回执冲突（引擎构造调用恒为二参字符串） |
| `boolean_domains.rs` | 12 | 区间/真集推理方向 |
| `member_choice.rs` | 11 | 记录型选择的类型校验（适配器先行拒绝） |
| `case_orientation.rs` | 9 | 完成度/时间/SQL 守卫的方向化 |
| `source_decimal.rs`、`tuple_observation.rs`、`canonical_names.rs` | 各 3 | 不可构造的溢出/类型检查/未调用委托 |

按证据类型：前端先行拒绝 164、全量零执行/未找到形态 90、规范化顺序挡掉 54、预算守卫 20、类型/命名不可构造 2、其他机制类 33（折叠、不可构造、REMAP 定位不明等）。

### 机制挡掉清单（签字例外候选）

按备注证据把 361 个待裁分成七类，前五类有机制或实测依据，适合作为签字例外候选：

| 类别 | 点数 | 代表点 | 依据 |
| --- | --- | --- | --- |
| 适配器/前端先行拒绝 | 149 | `business_event:401`、`boolean:30`、`business_entry:128` | 适配器原文拒绝，内核分支是二道防御 |
| 零执行未找到形态 | 93 | `canonical_order:179-181`、`binop_casewhen` 预算族 | 合并语料计数 0，未构造出合法形态；需能力补齐后重测 |
| 全局/候选预算 | 32 | `boolean_domains` 真值表族、`realtime_state` 证明族 | 名字/候选一多就撞全局 `candidate_nodes` 预算 |
| 前置规则改写 | 29 | `boolean:44`、`casewhen:111`、`casewhen:209` | 判空臂提前/字面量折叠，后段函数看不到形态 |
| 类型/命名不可构造 | 14 | `business_entry:864`、`composite:13` | 需要带 `$`/方括号的参数名或特定类型 |
| 比较规范化（null 恒右） | 4 | `casewhen:292/293`、`case_orientation:172` | 源码 `null == x` 渲染为 `x == null` |
| 其他/待归类 | 40 | `case_orientation:255/257`、`completion:43` | 行号随重构失效或证据尚未归类 |

**需要负责人做的事**：逐簇确认处置口径——签字例外、删除对应语义块（如 SQL UNKNOWN 块）、或保留待裁并写明复审条件（例如前端支持可空数值/日期、或记录身份比较后重新评估）。

## 验收与推送

- 先核对设计和源程序的完整业务语义，再写独立 expected。用种子派生正式 CLI E2E，分别校验实际 LLVM 目标计数及完整断言。命中但断言红时保留正确 expected，明确登记 FAIL；不能用相邻行或外层闭包计数替代目标路径。
- 真正的二道检查只有在证明全部生产者和公开入口均不能触发后才改 `unreachable!`，按总说明单列排除，不当成命中。已文档化的性能诊断用种子和正式派生用例验证目标日志确实出现（阶段、字段、计数），且 PERS 不变。
- 每次成果直接非强制推送共享备份分支，逐点写 `Coverage-Target:`（仓库相对路径、当前行号、冻结 ID）和 `Fast-Check:`。本期结果只写自己的 `results.tsv`。
- `snapshot_line_hint` 只是定位线索；`REMAP` 按总交接的收口规则处理：旧源取得到就对旧源，取不到时"当前源码 + `frozen_anchor` + 行为"三项一致才可销账，否则记 `REVIEW [定位不明]`，不能仅凭当前行号销账。
