# 三期：关系代数、SQL 与序列范围

三期接 **216 个尚未处理的 B107 冻结点**（129 行、87 个分支方向）。按这里两份 TSV 工作，入口、证据、断言和备份要求见[总交接与完整处置原则](../README.md)。先从当前备份分支同步，按 AGENTS 要求读官方设计原文；第五章是关系与范围的直接依据，PERS、业务至上和统一定形同样不能绕过。

## 负责文件

均位于 `implementation/packages/normalizer/crates/`，只负责其中账本列出的点；在移交前已销账的历史点仍由原期记录。

- `normalizer-engine/src/kernel_input/business_relation.rs`
- `normalizer-engine/src/kernel_input/business_sql.rs`
- `normalizer-engine/src/kernel_input/source_range.rs`
- `normalizer-engine/src/kernel_input/source_arrays.rs`
- `normalizer-engine/src/kernel_input/source_map.rs`
- `normalizer-engine/src/formatting/sql.rs`
- `normalizer-engine/src/formatting/sql/business_value.rs`
- `normalizer-ir/src/local/relation.rs`

## 待复验候选

移交时备份了 **7 份候选草稿**。部分用例已进入正式测试树，当前归宿见 [results.tsv](results.tsv)。先核对每个 ID 的当前归宿及是否重复，再通过 `git apply --check` 后单独应用所选补丁，运行本期正式 CLI fast check，按实际断言和精确正计数销账。已有同名或同目标用例时不要叠加。变动过的行号必须证明同一条件、路径和方向，不要只拿相邻行代替。

| 候选补丁 | 目标和已有证据 | 接手动作 |
| --- | --- | --- |
| [01：原生记录不能推成物理列类型](candidates/01-reject-physical-record-column.patch) | `business_relation.rs` L371、`business_sql.rs` L56 均命中。完整拒绝断言通过；先读出标量字段的对照合法。 | 复验正式拒绝定位，不产出 PERS。 |
| [02：整数范围 min 不是 SQL 行标量函数](candidates/02-reject-range-minimum-as-sql-row-scalar.patch) | `business_relation.rs` L411 命中；先用正确的原生标量表示求 cap，再进入行谓词，对照通过。 | 复验该明确范围限制，不把它扩大成不能比较标量。 |
| [03：包含关闭标记的范围](candidates/03-review-inclusive-closing-index.patch) | `source_range.rs` B279:0:1、L284 候选命中；关闭标记的索引来自同一已取得数组，`i+1 <= length`。当前实现拒绝。 | **待复核预期**。上下界和查找语义有对照；应再独立证明完整定形唯一，不能仅凭几个对照槽直接销账。 |
| [04：一个数组的界不能证明另一个数组](candidates/04-reject-bound-from-a-different-array.patch) | `source_range.rs` B281:0:1 候选映射到 282 并命中。归属仍是上界失败条件；换成第二数组自身上界的对照通过。 | 重核移位后的分支身份、源位置和明确拒绝归因。 |
| [05：SQL FIRST 不自动提供数组下标的域](candidates/05-reject-sql-first-as-array-domain.patch) | `source_range.rs` B278:0:1 候选映射到 280，L285 同行，两个候选计数均命中。以数组自己的长度约束的对照通过。 | 检查从 SQL 选出的标量和真实数组位置域是两件事。 |
| [06：小写 or 也按局部关系谓词限制拒绝](candidates/06-reject-lowercase-disjunction.patch) | `local/relation.rs` B499:1:2 命中，完整拒绝断言通过。 | 保留 SQL UNKNOWN，不改成宿主布尔语义。 |
| [07：first 不能写成累计赋值](candidates/07-reject-accumulating-first.patch) | `local/relation.rs` B332:0:1 命中，完整拒绝断言通过。 | `first` 只选择一次，不能擅自变成 `+=`。 |

三期只记自己的 `results.tsv`，每条结果附对应已备份的源码提交。不得把本交接或草稿目录带入 main。

## 当前进度（按总交接的三数口径）

按 [837b3e51 的逐点台账](https://github.com/chuxiaoying/normalizer_public/blob/837b3e5104f28e8181e4d77e7b35938201c71165/coverage-handoff/phase-3/results.tsv) 核对：

- 216 个冻结点，已移出 19 个，有效分母 197。
- 62 个已命中，其中 57 个断言通过，5 个命中留红；135 个仍待处理。留红按冻结点计数，同一个失败用例可能命中多个点。
- 正式诊断专项用例验证节点日志，同时核对开关前后的完整 PERS；诊断进程和默认进程的命中证据分别记录在 [results.tsv](results.tsv)。

## 已有资产

- `results.tsv`：每个冻结点的归宿、证据与说明，标签只用总交接「未覆盖点的归宿」表中的词。
- `blind-spots-current.tsv`：**按当前 HEAD 全量插桩重算**的盲点清单（未执行行 + 零向分支，含当前行号与代码文本）。旧锚点多数已漂移，定位时以这份为准。
- `../implementation/docs/ir-syntax.md`：`@normalizer-ir` 的实测写法与已知报错写法，写用例前先读。

## 已标定的判据（可复用）

1. **主动不可达**：三条入口全被准入拒绝，或全仓唯一构造者恒传常量，且该分支两方向计数为 0。
2. **穷举候选**：锚点有多个候选、且这些候选**全部**不在当前盲点清单中 → 无论真身为哪行都已覆盖（只适用于行级点）。
3. **待签**：用户层找不到写法，但"注册名从哪来"未查实，不判不可达。
4. 分支数据用 `llvm-cov export` 取（`show` 对部分文件不输出分支行），同一行有多条分支，记账须带列号。

## 已知入口（本轮追查结果）

`business_value.rs` 的 `proof_boolean_domain`（110–122 行一带）只由 `receipts_available`（同文件 144 行起）调用；进入该证明要求：**域（active）含 CASE、且该域不会观察 SQL UNKNOWN**。所以要覆盖这一簇，需要构造"带 CASE 守卫的布尔取值"这一形态；普通的 `throws … when <含 CASE 的比较>` 只会让它出现在 throws 条件里，不会进入该函数。进一步追查：入口在 `sql.rs:502`——只有当一个表达式命中**业务观察投影**（`ctx.business_observation_projections`）且 `receipts_available(value, ctx.business_evaluation_guard, ctx)` 成立时才会进入；也就是说需要"带 CASE 的业务求值守卫 + 业务观察投影"，这是业务计划（第六章）的形态，普通查询与 throws 守卫都到不了。

- 设计核对：第六章未对该"业务观察投影 + CASE 求值守卫"组合给出规定（全文只讨论可观察性判断，不涉及该渲染构造）。按总交接的归宿表，"设计未覆盖、两种理解都说得通"应记 `[待裁]` 而非 `[待补回归]`；建议由负责人裁定该簇是否属设计义务。

## `protected_failure_prefix` 一簇的入口结论（实测）

调用链：`sql.rs:617` 渲染任一 `&&`/`||` → `business_value::format_guarded_boolean` → `lazy_operands` → 条件满足时 `protected_failure_prefix`。

已测形态（均未进入 381 行，即从未调用 `protected_failure_prefix`）：

| 形态 | 结果 |
| --- | --- |
| `client.ok() && affected > 0`（端口回执 + 写回执） | 362 判定后提前返回 |
| `(flag ? client.ok() : false) && affected > 0` | 同上 |
| `a = ok(); if (a) b = ok2(); return a && b;` | `lazy_operands` 返回 None |
| `(flag ? x : y) && client.ok()` | guard 被选为可用的非 CASE 操作数，379 为假 |
| `(flag ? ok() : ok2()) && more` | 同上 |

判据（来自该函数 docstring）：它要分解的是 **positive failure conjunction**——由失败条件构成的合取，而非任意三元 CASE。因此需要 `first … else` 一类由内核生成 total CASE、且分支是失败测试的形态。

### `protected_failure_prefix` 的进入条件（读码 + 实测钉定）

`business_value.rs:378-381`：

```
378  if matches!(op, ShortCircuit::And) {
379      if !receipts_available(guard, domain, ctx) || guard.as_case_when().is_some() {
380          if let Some(tests) =
381              protected_failure_prefix(guard, domain, ctx).filter(|tests| tests.len() > 1)
```

要进入 381，`guard` 必须满足二者之一：**其回执在当前域不可用**，或**它本身是一个 total CASE-WHEN**。

已实测：以 `first … else` 生成的布尔、三元 CASE、端口回执、依赖式三段式作 guard 时，379 一律为假（guard 可用且非 CASE）。因此下一步应构造"回执不可用"或"字面 total CASE"的 guard。

配套语法更正：`first` 作用于**已物化行**时不要再写 `order by`，否则载体阶段失败（单变量对照 M0/M5 通过、M3/M4 失败）。

**再精确一层**：379 行用的是 `guard.as_case_when()`（部分 CASE，无 ELSE），不是 `as_total_case_when()`。因此带 ELSE 的三元/完整 CASE 永远不满足该条件；已实测 `((flag ? x : y) && ok()) && ok2()` 仍在 327 处因 `stopped != Some(false)` 返回 None（331 命中、328/329 为 0），说明 first-match 归一化产生的分支带"停止"语义，进不到 328 之后。

**`stopped` 的实质**：全仓检索 `stopped` 只出现在 `business_value.rs`，可见它是 `as_total_case_when()` 返回的分支**取值表达式**；`stopped.as_bool() == Some(false)` 即"该分支的值是字面 false"。因此 328–337 这些点要求守卫 CASE 的每个分支取值都是字面 `false`（非停止分支），而 `(a&&b)&&c`、`(flag&&ok)&&ok2` 等形态归一化出的分支取值是 `true`，一律在 327 处返回 None。

### `sql.rs:335` col43 的入口（`business_inputs.is_none()`）

全仓检索 `format_expr_sql(` 只有一个调用点：`kernel_execution.rs:846` 的 profiling 分支，参数是 `&path`（关系路径表达式）；而 `FormatCtx::new()` 是唯一把 `business_inputs` 置为 `None` 的构造（`sql.rs:51`）。因此 `335` 的 col43 为真只可能发生在**"对含 CASE 的路径表达式调用 profiling 渲染"**时——路径里出现 CASE 的唯一位置是**下标表达式含三元**（如 `values[flag ? 1 : 0]`）。实测：普通含 CASE 用例、开启 `NORMALIZER_DEBUG_CATEGORIES=kernel_execution.node` 后 col43 仍为 T0/F1。

**已排除**：`values[flag ? 1 : 0]`（下标含三元）+ 开启 `NORMALIZER_DEBUG_CATEGORIES=kernel_execution.node`——profiling 分支确实执行（日志有 `kernel_execution.node#1 … node=ArrayRead`），但 `335` 的判定为 col12 T8/F2、col43 T0/F2：含 CASE 的那两次里 `business_inputs` 仍是 `Some`，说明路径表达式中的三元在进入渲染前已被归一化折叠。要命中 col43，需要"不被折叠的 CASE 出现在路径表达式里"。

## 新增种子用例的登记步骤（实测，缺一条就红）

新增一个种子用例要同时改六处，任何一处缺失或位置不对，`node --test` 会依次报出不同的断言错误：

1. **种子文档**：`tests/seeds/topics/<topic>/<seed-id>/README.md`（是**目录 + README.md**，不是单个 md 文件）。四节结构：设计意图 / 输入原始代码 / AI 预处理结果 / 归一化最终结果（贴实测 PERS）。
2. `tests/seeds/seeds.yaml`：`<seed-id>: topics/<topic>/<seed-id>`（写目录路径，**不带 `.md`**）。
3. `tests/seeds/seed-manifest.yaml`：顶层依次是 `topics:`（主题→路径）、`compositions:`、**`seeds:`**；种子条目要放进末尾的 `seeds:` 映射，形如 `  <seed-id>: { kind: topic, topic: <topic>, related: [...] }`。放进 `topics:` 会写坏主题表。
4. `tests/seeds/seed-plan.yaml`：在对应主题的 `seeds:` 列表内插入 `id/status: seeded/test_status: covered/surface/focus`，并把文件头部 `total` 与 `seeded` **各 +1**。
5. `tests/e2e/catalog.yaml`：在 `seeds:` 映射内、`pending: []` **之前**插入 `  <seed-id>:\n    source:\n      - <Entry>`。
6. 案例目录：`tests/e2e/cases/topics/<topic>/<seed-id>/<Entry>/original/{case.yaml, src/*.java}`；`case.yaml` 的 `expected` 与 PERS 一致。

对应报错顺序（便于定位漏了哪一步）：`Seed metadata must cover every test seed exactly once` → `Test seed is missing from the denominator plan` → `Seed plan total does not match its entries` → `Seed plan seeded count does not match its entries` → `Seed plan test status disagrees with the CLI catalog` → `Invalid registry entry`（seeds.yaml 写成文件而非目录）→ `Test seed catalog must cover all seed documents`。

### 盲点清单的统计口径（统一为 export region）

`blind-spots-current.tsv` 现按 `llvm-cov export` 的 **region 起点**统计：`is_region_entry && count == 0` 记为未执行行，`branches` 中 `True+False == 0` 记为未求值分支。早先一版按 `llvm-cov show` 的文本过滤得到 170 条，口径不同、不可与新版比较，已以新版为准（当前条目数见文件行数）。

### 行号位移提醒

`source_arrays.rs` 在把 `get()` 的越界守卫改为 `unreachable!()` 时新增了 6 行注释，该文件自此行号整体下移 6 行。按行号定位本文件的点时，请以锚点解析（`resolve.py`）为准，不要直接套用旧清单里的行号。

## 已筛过并排除的"二道防御"候选

以下位置看似防御性返回，但读码后确认**可达**，不得按第 72 行改为 `unreachable!()`：

| 位置 | 为什么可达 |
| --- | --- |
| `business_relation.rs` `owned_column_domain` 的 `owner != table` | 调用点的限定名来自行值路径，与声明表名可以不同 |
| `source_arrays.rs` `concrete()` 的 `Selection｜Unreachable => None` | 这两个变体存在且会被构造，`None` 是它们的正常语义 |
| `business_value.rs` `plan_short_circuit` 的 `may_observe_sql_unknown → None` | 任一项可能观察 SQL UNKNOWN 即触发，属正常拒绝 |
| `sql.rs` `array_name` 的 `!Lit::Int(i) → None`、`i<0` 等 | 非字面量/负下标是合法拒绝路径 |

已确认可改的两处：`source_range.rs` 的 `empty range operand`（`Scalar::Path` 唯一构造为 `vec![n]`）、`source_arrays.rs` 的槽位越界（常量下标＋具体长度＋可证越界写被丢弃）。

### 待人工复核的 REMOVED 记录（自动审计未通过）

用"当前行是否含 `unreachable!`"做自动审计时，24 条 `REMOVED` 中有 20 条未通过。**该审计本身不适用于两类记录**：①按准入证据判定、未改代码的（`$` 前缀、`value.input`、越界候选等）；②锚点被 `unreachable!` 替换后原文消失的。因此不能据此改账。

需人工复核的是下列诸条（当前行仍为普通诊断，与"已改 unreachable"的记录不符）：`business_relation.rs` 的 `705:0:1`、`711`、`712`、`713`、`936`、`945`。复核方式：用锚点重新定位，确认其当年是按"改 unreachable"还是"准入证据"登记的，再决定维持或降级为 `REVIEW`。

### 全量分片 pattern 需随种子里更新

本阶段用的 10 组分片正则（按 seed 名枚举）是在新增种子之前生成的。新增 `java-external-failure-conjunction` 之后，用旧分片跑全量**不会执行该用例**，于是它覆盖的行在报告里仍是 0——按此审计会把正确的 `HIT` 误判为失效。

因此：每次新增种子后，必须重新生成分片正则（或改用能枚举全部用例的跑法），再做"全量计数复核"。已知受影响的有 `sql.rs:599`、`sql.rs:1035`、`business_value.rs:216`–`219` 等由新用例带来的命中。

### HIT 复核结果（新分片全量，4205 用例）

用重建后的 10 组分片重跑全量（tests 4205 / pass 3756）后复核 38 条 `HIT`，**29 条计数仍为正**，9 条未通过：

- **锚点失效（4 条）**：`source_range.rs` 的 278/279/281（我把 `empty range operand` 的 `fail` 改成了 `unreachable!`，原文锚点不再匹配）、`source_arrays.rs:160`。需按新代码重新定位。
- **全量计数为 0（5 条）**：`sql.rs:599`、`sql.rs:1035`、`source_range.rs:285`、`business_relation.rs:1247:0:1`、`business_value.rs:219:0:1`。这些记录的 `case_or_proof` 写的是探针（probe-*），全量套件并未覆盖；按总交接"以正式种子派生测试"的要求，它们应补成正式用例，或按手册降级为 `REVIEW [待补回归]`。

未改动台账：先记录，待决定探针命中是否保留为 HIT。

### 记录：`array subscript must be a constant` 不是二道防御

`normalizer-ir/src/local/relation.rs:197-199` 把下标解析为 `sum(t)`（任意算术表达式）后放进 `Scalar::Indexed`，因此"下标非常量"在语法上是可能的，`source_arrays.rs` 里要求常量下标的检查**真实可达**，不得按二道防御改为 `unreachable!()`。

尚未解决的只是"如何写出通过准入、又保留下标表达式"的坏程序：已试 `values[i]`（区间变量）、`values[offset]`（参数）、`values[offset] = 7`（写），三者都停在 `[NORM-PROJECT] stage=carrier` 的预处理提示（`skill=usage/skills/normalizer-preprocess/SKILL.md`），未到该检查。

### 诊断消息 → 冻结点 索引（`rejection-index.tsv`）

为了用"反例"追防御点，生成了 `rejection-index.tsv`：每个 REVIEW 冻结点一行，列出它当前解析到的行号与附近提取到的诊断消息。用途是**从消息反查该写哪种坏程序**。

局限（使用时必须注意）：①消息是从行号 ±4 行内抓的第一个字符串，锚点漂移的点会抓错（例如 `business_relation.rs:711` 解析到 670 行、抓到的是 `scalar first needs a bound numeric array`）；②152 条里只有 17 条抓到消息，其余是纯计算分支、没有诊断文本。因此该索引只作**起点**，真正落账前仍要用插桩确认计数与方向。

### 记录：`array subscript must be an exact integer` 的三条入口探索

目标消息在 `source_arrays.rs`（冻结点 `119`、`616`）。已试：

| 写法 | 实际拦截点 | 结论 |
| --- | --- | --- |
| `values[true]` | `integer range requires an exact integer` | 被区间整数性先拦，未到目标 |
| `values[i + 0]` | `index projection cannot prove its subscript stays within the sequence` | 被下标可证明性先拦，未到目标 |
| `first from [0, length(values)) as i yield values[i] else 0` | 无拒绝，正常产出 PERS | 区间变量下标**合法**，此路不通 |

尚未尝试的入口：数组**写**路径（`values[offset] = v`）与数组**比较**（`left == right`）。另记：区间上界必须写成 `length(values)`，写 `length` 会报 `unknown integer range operand length`。

### 记录：`unsupported collection row field type` 可达，不是二道防御

判据是 `matches!(ty, Ty::Integer | Ty::Bool | Ty::Text)` 不成立（`business_relation.rs` 当前 940）。IR 的类型系统本身允许数组类型：`normalizer-ir/src/executable.rs:71` 有 `Seq(Box<ValueType>)`，`"seq<number>"` 等写法可解析。因此"行字段是数组"在语义上可达，该检查**不得**按二道防御改为 `unreachable!()`。

构造入口尚未找到：`yield { id: b.id, tags: values }`（数组参数投进行字段）在准入即 `[SOURCE-PARSE-FAILED]`。待试方向：记录字面量里放局部数组、或经既有记录的数组字段。

### 记录：泛化错误 `the adapter could not build a checked executable` 是适配器诊断缺口

该文案是 `java-frontend/src/lower_to_ir/emit.rs:232-239` 的**兜底**：`lower_graph` 返回 `None` 且没有通过 `rejection` 记录具体原因时才用它。也就是说它表示**适配器静默放弃**，不是内核的语义拒绝。

含义有两条：

1. 用它写反例**打不到内核的防御点**——程序在适配器阶段就没了，内核检查根本不会执行；
2. 这类静默放弃本身是适配器的诊断缺口（`preprocess::required` 的指引里也写着"如果原代码符合纯净工程规范，请报告适配器缺口"）。

因此后续构造反例时，若看到这条文案，应判定为"此入口走不通"，改换入口，而不是当作已命中的拒绝。

### 记录：`local array identity is not acquired`（`source_arrays.rs:257`）的触发条件

走到该 fail 时数组只可能是 `Concrete` 或 `Unreachable`（`Selection` 已在 228 行单独分发进 `yes`/`no`），而 `Concrete` 必返回 `Some`，故**唯一触发变体是 `LocalIntArray::Unreachable`**。

`Unreachable` 的构造点只有三处：`source_arrays.rs:214`、`kernel_execution.rs:1770`、`:1789`，都在 `node_operand(...)?` 返回 `None`（路径已死）时产生——即"数组创建发生在死路径上"。消费该值的聚合又要求当前路径存活，两者矛盾。

据此该点**倾向二道防御**，但还需一条证明：不存在"把 Unreachable 存进状态/字段、再在存活路径上读出"的途径。在有这条证明之前，仍按 `待补回归` 保留，不改 `unreachable!()`。

### 补充：`Unreachable` 的路径语义（签名层面）

`kernel_execution.rs:327-340` 的 `node_operand` 返回 `Result<Option<(Value, Expr)>>`：路径可证为假时返回 `Ok(None)`（334-335 行），否则返回值连同更新后的路径。`NewIntegerArray` / `ZeroIntegerArray` 在拿到 `None` 时返回 `Value::LocalIntArray(Unreachable)`（1770、1789 行）。

因此 `Unreachable` 的语义是"该语句所在的路径已死"。要把 `source_arrays.rs:257` 定为二道防御，还差一条不变量证明：**死路径上的值不会被写进 `Env` 并被活路径读出**（即在 `Env` 写入处同样按路径守卫）。在补上这条之前，该点保持 `待补回归`。

### 补充二：`Env` 是普通映射，没有统一写入收口

`type Env = BTreeMap<String, …>`（`kernel_input.rs:500`），写入是各语句执行点直接对映射插入，**没有单一收口可用来证明"死路径上的值不会写入"**。因此 `source_arrays.rs:257` 的二道防御证明需要逐写入点审计，成本高于本阶段单点处置的预期。

处置建议：该点保持 `待补回归`；若后续要定论，应先给 `Env` 增加带路径守卫的写入接口（或在执行器层统一收敛），再回来说明"死值不会复活"。

### 记录：`range operation requires a declared integer output`（`source_range.rs:350`）的入口

该 `need(prior.ty() == Ty::Integer)` 只在**累加**（IR 的 `+=`）分支上触发，要 prior 的类型不是整型。实测：

- `long total = 0; /* @normalizer-ir total += sum from [0, 3) as i yield i */ return total;` **通过**并产出 PERS（`R: '3'`）——说明 `long` 在类型层面同样是 number，`ty() == Ty::Integer` 成立；
- 试图先用 `(int) total` 强转再返回，反而触发 `[NORM-EXPRESSION] stage=execution` 的"输入不满足当前规范 Java 合同"。

结论：Java 层无法造出"非整型 prior + 区间累加"的组合（`+=` 要求数值），该检查在 Java 输入下**很可能不可达**；但缺一条"IR 层也产不出文本/布尔 prior 的累加"的证明，暂留 `待补回归`。
