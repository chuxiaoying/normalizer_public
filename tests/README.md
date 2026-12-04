# 从种子到完整 CLI 验收

从仓库根目录运行：

```sh
implementation/tools/normalizer test business-examples
```

统一 E2E 同时运行[业务清单](e2e/catalog.yaml)中的种子用例和适用的 [CLI 诊断用例](e2e/cli-diagnostics.mjs)。统一准入要求仓库没有单测、适用 E2E 全部通过、E2E 覆盖无盲点，以及 Rust 格式通过。覆盖口径见[测控方法论](测控方法论.md)，脚本配置和推送门禁见[验证入口](../implementation/docs/validation.md)。

[`regression/` 下的 `run.sh`](regression/run.sh)承接上述命令，执行预检、分片调用 [E2E 测试入口](e2e/business_examples.test.mjs)、采集覆盖，并将红例和盲点账本写到仓库外。推送主干时，[pre-push 钩子](../.githooks/pre-push)在待推提交的独立检出中调用同一个命令。

## 定向复现

```sh
implementation/tools/normalizer test business-examples --case 'control-early-return / Early.choose / original'
```

按完整用例名或唯一的 `case.yaml` 路径筛选。用例名由「种子 ID / 清单入口 / 用例目录名」组成。修复后用这轮独立覆盖核对为原例改动的实现；完整验收运行全量入口。

## 登记及文件布局

[`seeds/`](seeds/README.md) 保存可读的语义种子和登记索引；每颗种子的主用例和所有派生工程均保存在该叶子内。设计规则只在[设计章节](../design/README.md#设计章节)定义。

[测试入口](e2e/business_examples.test.mjs)运行同一个用例集合。生产 CLI 的诊断合同放在 [CLI 诊断用例](e2e/cli-diagnostics.mjs)，业务输入由[登记清单](e2e/catalog.yaml)和各叶子目录管理，`harness/` 负责登记、加载和断言。用例树只存正式用例所需要的输入与断言；发现额外路径会报错。

已归类主用例按[种子树](seeds/seed-tree.yaml)的节点 ID 存放在 `seeds/primary/<大类 ID>/…/<叶子 ID>/`，其中 `seed.yaml` 是正文，`original/case.yaml` 和 `original/src/` 是正式断言与输入。收集器按主用例的实际入口将它作为 `original` 运行。

其他入口原例和具名变体存放在所属叶子的 `cases/<测试登记 ID>/<入口>/<用例名>/`。同一叶子可以承接多个历史登记，[CLI 清单](e2e/catalog.yaml)按种子 ID 登记运行方式和入口。Java 入口目录使用调用名，独立 TypeScript 将定位符里的 `#` 写作 `--`，前端场景用「场景名--入口名」区分。参见[早返回原例](seeds/primary/kernel/fundamentals/conditional-reduction/cases/control-early-return/Early.choose/original/case.yaml)和[取负变体](seeds/primary/kernel/fundamentals/conditional-reduction/cases/control-early-return/Early.choose/select-negative-fallback/case.yaml)。

| 字段 | 内容 |
|---|---|
| `entry` | 分析工程相对路径和精确调用定位。以 [CLI 的入口格式](../usage/cli.md)为准。 |
| `expected` 或 `reject` | 二选一：独立推导的完整 PERS，或 `reject.fragments` 精确核对诊断。拒绝首项必须是期望的主诊断码，后续项匹配该诊断的内容；`reject.kind` 核对诊断类别；`reject.location` 独立核对诊断中的源码位置，不依赖是否登记类别。 |
| `capacityDetail` | 资源边界用例仍须登记并校验完整 `expected`。分析完成时逐字段比较 PERS。只有实际以 `ANALYSIS_INCOMPLETE` 和 `panic_kind=CAPACITY` 退出、输出为空、且原因与此字段指定的资源一致时，才接受未完成。候选节点限额用已有的 `candidateBudget` 明示。 |
| `projectRoot: entry-file` | 用于 Java 或独立 TypeScript 准入拒绝变体，把现有入口源码文件而非工程目录交给正式 CLI。仍须声明 `reject` 和合法入口定位。 |
| `projectRoot: module-only` | Java Maven 准入拒绝变体：只提交含入口源码和根 `pom.xml` 的模块，夹具中的 `parent/pom.xml` 放在模块的同级目录，用于核对不能从提交根目录之外取得父清单。 |
| `profile` | Java 拒绝用例可用 `diagnostic-debug`，对同一输入分别关闭、开启诊断调试，核对同一拒绝合同。成功 Java 用例可选的性能日志合同：`kernel-input-prepare` 验证入口准备事件；`kernel-node-path` 验证早返回和继续路径的节点记录，可用 `nodePaths` 列出应出现的路径表达式，每项保留表达式的换行；`kernel-node-choice-paths` 验证同一次成员选择在零值和非零路径上分别返回哪次选择的结果；`kernel-node-receipt-paths` 验证短路外部调用的事件顺序、路径中的回执编号和 CASE 守卫，开启日志后完整 PERS 逐字节一致；`math-normalize` 验证数学化简定点摘要及缓存权重受限时的同一 PERS；`math-cache-eviction` 核对正常容量下实际发生缓存回收，且不改变完整 PERS；`math-casewhen-group` 验证多臂 CASE 分组日志。`math-coverage-proof` 验证条件覆盖证明摘要；`math-proof-budget` 验证证明额度不足时记录跳过，且既有备用路径能生成同一 PERS；`math-path-proof` 核对路径蕴含转用一般化简时的日志；`math-affine-budget` 验证在多个显式可选证明额度下，保留相同的联合约束和自由输入。使用同一入口分别关闭、开启日志，PERS 必须字节相同；不以耗时大小判输赢。另有 `math-budget-config` 对照错误的 CLI 预算配置：正常配置核对完整 PERS，非数字或不能按 UTF-8 解码的预算值都明确拒绝且不产出 PERS。`math-step-exhaustion` 验证合法步数预算用尽时明确报告分析未完成、不交付部分 PERS；`math-nested-step-exhaustion` 针对需要在内部继续化简的输入，核对有限步数预算耗尽时也不会漏出半成品；`math-candidate-exhaustion` 验证候选枚举预算耗尽时明确报告对应预算，不交付部分定形。 |

`math-candidate-fallback` 用 `candidateBudget` 指定对照运行的候选节点限额，省略时使用 70。对照运行必须成功并逐字节交付同一完整 PERS。

测试包清单准入的变体可在用例根目录放置 `package.json` 或 `pom.xml`，执行器将它与源码一起复制到分析工程。若考察本地 Maven 父 POM，Java 用例可随根 `pom.xml` 附上只含父 `pom.xml` 的子目录，保留原相对路径。每个用例目录的 `src/` 保存真实源码与完整路径，不放框架原件；`case.yaml` 只登记上表中的入口和断言，不进入 CLI 输入。用例不保存相对原例的补丁；同一语言和场景下，入口、分析源码及包清单均相同的用例不可重复登记。执行器把 `src/` 原样复制到独立临时工程，用[正式 CLI](../usage/cli.md)运行，不从种子 Markdown 拼接源码、不重放预处理补丁，也不调用 AI。成功时先验证结构，再逐字段比较完整 PERS；拒绝时核对非零退出、空 stdout 和具体诊断。

`math-candidate-fallback` profile 以 70 个候选节点的有限预算重跑成功用例，要求与默认预算交付相同的完整 PERS，用来检验可选候选被跳过时的回退。

`math-candidate-exhaustion` 可选 `candidateBudget` 非负整数，指定限额运行的候选节点预算；省略时为 0。测试仍先以正常预算检查完整 PERS，再核对限额运行明确中止且不交付部分结果。

## Java 原生语法覆盖

[种子区的语法索引](seeds/java-syntax-coverage.yaml)通过「种子 ID / Java 清单入口 / 用例目录」引用这里已有的正式用例。运行正式回归时先校验每条引用及其预期类型：漏登记、删错目录、把成功断言改为拒绝，都会报错。索引不增加执行次数，不决定哪些用例执行，也不代表上次运行的通过状态。报告时把索引登记数、正式回归通过数和代码覆盖率分开。

## 前端种子与测试的边界

TypeScript 源码与场景用例优先验证 [语言入口种子](seeds/topics/language-entries/README.md)特有的类型绑定、求值时点和边界行为。同一统一 IR 已有 Java 用例验证时，不为换一种语言重复测试共享内核。

原始模板及改写对照在测试种子里；运行用例只保存纯净 TypeScript 和独立断言。每个变体仍须能说明相对种子改了哪项观察或准入条件；不能靠原件差异区分相同的 CLI 输入。

## 如何写预期

从[设计章节](../design/README.md)、源码和真实观察范围独立推导。[统一定形](../design/chapters/08-统一定形.md)裁决唯一表达形式，含 [LET 的整值比较](../design/chapters/08-统一定形.md#cf-09-let-的整值比较)。等价变体仍须写出同一份完整预期；实际输出只有经独立核对、确认是唯一规范答案后，才可用来更新旧预期；验收时不重写实际值，也不省略真实异常或效果。正式回归只管理可复验的种子派生用例，不存单次审核和运行记录。

## 从种子补齐测试

1. **验一个规则。** 从最小原例写完整分析工程和独立推导的完整 PERS 或拒绝。正式输入不读取种子的 Markdown 作为预期值。
2. **验它能区分。** 等价写法保持入口合同并使用同一预期；把一个前提改成不成立，单独断言本来应该变化的结果、效果或拒绝。关键交互要有对照，比如「复用旧行」与「写后重新读取」，不能只断言两边都满足的性质。
3. **验失败与修复。** 先用正式 CLI 重现已知缺口；计划或尚未登记的失败复现不计入覆盖。修复后以同一份独立预期回验，再运行完整正式回归。不把已知错误输出或错误拒绝收进清单换绿灯。
4. **分开报告。** [种子分母计划](seeds/seed-plan.yaml)回答哪些语义场景已有种子；正式回归回答登记了哪些断言、执行结果怎样。covered 表示种子已有登记用例，不代表它涉及的全部前提和组合都已覆盖。

## 测试实战区

[测试实战区](practice/README.md)存放可独立运行的完整业务练习工程，与正式回归目录分开。实战不登记为回归用例，不计入覆盖率。
