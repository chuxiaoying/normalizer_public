# 测试种子目录

种子用原始代码、预处理结果和独立预期例证[设计章节](../../design/README.md)。从种子派生正式 CLI 验收；若种子的断言与设计冲突，按设计裁决，不从用例反推规则。

## 入口

- [基础主题](topics/README.md)按独立语义能力阅读。
- [联合主题](compositions/README.md)专门阅读多主题交互。
- [Java 原生语法覆盖](java-syntax-coverage.yaml)从源码写法反查种子和正式用例，不另建种子树。
- [种子树](seed-tree.yaml)决定已归类主用例的路径；[待归类清单](seeds.yaml)保留旧种子原文的位置。
- [种子语义元数据](seed-manifest.yaml)记录主主题、关联主题和种子类型。
- [种子分母计划](seed-plan.yaml)枚举应该覆盖的语义场景，`planned` 只表示待补的种子位置。
- [统一定形](../../design/chapters/08-统一定形.md)规定 expected 如何从等价表达中选择唯一代表。

目录由语义主张组织，不按语言或案例加入批次组织。一个种子只保留一个主主题。它依赖的其他能力写进元数据。只有组合本身成为测试重点时，才建立联合主题。

## 主用例、扩散与来源

从[种子树](seed-tree.yaml)自顶向下取各节点的稳定 ID，从 `primary/` 起逐级组成目录。在叶子目录读 `seed.yaml`（原始源码、预处理结果与预期）和 `original/case.yaml`（正式主用例），可执行输入放在 `original/src/`。例如，`kernel → collection-types → relational-algebra → independent-fold-sources` 对应[逐项求和主用例](primary/kernel/collection-types/relational-algebra/independent-fold-sources/seed.yaml)及其[正式断言](primary/kernel/collection-types/relational-algebra/independent-fold-sources/original/case.yaml)。

`seed.yaml` 的 `input`、`preprocessing` 和可选的 `notes` 使用 Markdown 文本，可放代码块和相对链接。预期使用结构化的 `expected` 或 `reject`，收集器核对它与正式主用例的断言一致。标题、分类、主用例意图与扩散规则取自种子树。

树上的 `primary_intent` 用一个原例说明要证明的行为。`expand` 写围绕这条行为可成组变化的方向。例如“组件属性与页面状态字段的绑定关系”可以生成多个 VO 消费用例；具体字段名、一次替换及对应断言留在派生用例里。同一叶子的 `cases/<测试登记 ID>/<入口>/<用例名>/` 保存其余正式用例，详见[测试区的布局](../README.md#登记及文件布局)保存。

[旧种子归宿账本](seed-origins.yaml)按原稳定 ID 追溯到基线版本。每条记录的 `source` 相对于基线的种子目录；已归类正文按树路径查找，待评原文按 `seeds.yaml` 查找。

| 归宿 | 如何复核 |
|---|---|
| `primary` 首次拷贝 | `seed` 指向新叶子，叶子目录保存从该来源选出的主场景、分析输入和预期。 |
| `merged` 后来并入 | `seed` 指向已有叶子，`contribution` 摘录实际写入主用例或扩散规则的内容。 |
| `derived` 正式派生用例 | `seed` 指出所属叶子，`case` 从叶子目录出发指向承接旧主张的正式用例。保留历史测试登记 ID 时，用例仍按原 ID 单独运行，在阅览器中归到目标叶子。 |
| `pending` 待评 | 尚未给出归宿时保留原文和既有用例。 |

## 种子树

[种子测试意图分类树](seed-tree.yaml)定义节点的稳定 ID、名称和测试意图范围。每个种子的“测试意图分类”按主要断言标出从大类到具体节点的中文路径；工具可用节点 ID 建立关联。

每个叶子最多归入一颗种子，用单值 `seed` 登记该种子的稳定 ID。一个种子只占一个叶子。遇到第二颗候选种子时，先核对是否能用同一条主张验收。符号入参的加、减、乘、整数商和余数可以在一颗基本演算种子中逐项举例。数学化简可以在一颗种子中组合多种定律，用具名变体覆盖边界和反例。只有需要独立评审的主张才拆成子节点，分别承接各自的种子。分支只描述范围，尚未归入种子的叶子可以留空。收集器核对叶子绑定与种子正文的分类路径。

## 从设计主张补齐种子

覆盖单位是**会改变验收结论的区别**，不看种子篇数。先从设计章节的对应规则列出规则的前提、观察和唯一结果，再查同一规则的等价写法、边界反例和关键交互。已有种子表达同一条规则时补变体；新增独立语义才在[种子分母计划](seed-plan.yaml)立项。

| 主张入口 | 补种子时必须能区分什么 | 首查现有种子 |
| --- | --- | --- |
| [符号执行](../../design/chapters/01-符号执行.md) | 逐语句和调用执行；完成以后不运行后续语句 | [控制流](topics/control-flow/README.md)、[循环与终止](topics/loops-and-termination/README.md) |
| [多重宇宙](../../design/chapters/02-多重宇宙.md) | 可合并的结果和不可搬动的状态、动作和完成路径；未发生不等于取得空值 | [控制流](topics/control-flow/README.md)、[状态与别名](topics/state-and-aliasing/README.md) |
| [数学化简](../../design/chapters/03-数学化简.md) | 法则成立与前提失效；子式变化能否解锁父式，不能靠恰巧相等的常量 | [表达式化简](topics/expression-simplification/README.md)、[数值域](topics/number-domain/README.md) |
| [AI救赎](../../design/chapters/04-AI救赎.md) | 原件与分析副本的同一观察；合法强类型入口与真正未闭合的类型、依赖或绑定 | [语言入口](topics/language-entries/README.md)、[外部边界](topics/external-boundaries/README.md) |
| [关系代数](../../design/chapters/05-关系代数.md) | 空、NULL、重复、顺序和读写边界；同一快照等价查询与写后重新取得 | [关系数据](topics/relational-data/README.md)、[集合](topics/collections/README.md) |
| [业务至上](../../design/chapters/06-业务至上.md) | 可忽略的宿主机制与有业务影响的同名操作；精确数值与显式舍入 | [数值域](topics/number-domain/README.md)、[外部边界](topics/external-boundaries/README.md) |
| [PERS登场](../../design/chapters/07-PERS登场.md) | 参数、环境、正常与异常完成、有序动作；特别区分不同取得与同一取得的复用 | [状态与别名](topics/state-and-aliasing/README.md)、[外部边界](topics/external-boundaries/README.md) |
| [统一定形](../../design/chapters/08-统一定形.md) | 等价输入得到唯一完整 PERS；守卫、排序键、LET 安全域和依赖确实变了仍可区分 | [统一定形](topics/unified-canonical-form/README.md)、[表达式化简](topics/expression-simplification/README.md) |

有设计主张但没有唯一输出形态时，先在分母保留场景；由设计章节的对应规则裁决后才完成种子。不把当前拒绝、当前输出或暂时可用的拼写写成理想预期。

## Java 原生语法覆盖

语义种子回答「应保持什么行为」，[语法索引](java-syntax-coverage.yaml)回答「哪种原生写法已经有正式断言」。按 Java 语法族列叶子，再去找种子和派生用例。不从当前解析器能接受的语法或覆盖报告反推清单。对业务行为或准入有区别的写法单列；不枚举空格、局部命名等无意义排列。

每片叶子写明要区分的行为。已有验收时，`seed` 对应现有语义种子，`evidence` 引用该种子的正式 Java 用例，格式为 `[清单入口, 用例目录名, pers 或 reject]`。拒绝证据只用于原本应拒绝的输入，不能给合法写法挂一个「目前拒绝」的证据。没有证据时标明缺口：`review` 待核对，`fixture` 缺正式用例，`implementation` 缺实现，`design` 待设计裁决。待处理叶子留在索引里，不计为已验，也不增补语义种子分母。

索引按 [Java SE 25 语法总表（JLS 第 19 章）](https://docs.oracle.com/javase/specs/jls/se25/html/jls-19.html)枚举正式语法。预览特性不计入这个分母。语言版本只界定核对范围，不表示 Normalizer 已支持该版本的全部语法。索引目前只登记已展开的语法族。后续按声明与类型、表达式与调用、语句与控制流、异常与资源等检查；语义相同的写法派生到已有种子，新的独立行为才增加语义种子。验收仍只走[正式 CLI](../README.md)。

## 覆盖模型

[种子分母计划](seed-plan.yaml)的 `seeded` 表示已有种子，`planned` 只表示待补位置。分母计划按原有测试登记 ID 统计，一个叶子可以承接多个登记；整树审核按绑定主种子的叶子计数。已有登记的 `test_status` 为 `pending` 或 `covered`，只表示 CLI 验收状态。收集器校验清单和分母计划一致；计划条目不计为测试通过，也不生成预期。

先独立列出会改变或保留业务观察的输入，再对照实现和现有测试。一个种子验证一条可独立判断的业务语义，依次看五个维度：

| 维度 | 要区分的业务观察 |
|---|---|
| 执行形状 | 路径、循环与终止、入口选择 |
| 数据形状 | 标量、对象、集合、元组、表与列 |
| 可变性 | 状态写入、别名、空值、观察取得域 |
| 计算规则 | 等价与不等价、约束求解、业务数值域 |
| 边界与预处理 | 库调用、关系指令、回调、异常与效果顺序 |

预处理的主张可涉及声明标记、局部调用替换、循环或关系指令、入口重组与明确拒绝。重点是 AI 交付物时，种子同时展示原始源码、预处理结果和理想 PERS（或明确拒绝）；重点是内核语义时，只做进入解析器的最小预处理。先由常量和边界检验两种写法是否可区分，再演算含变量的业务结果；绑定的不可变入参不是一次新的观察。

种子的术语、命名和例子也服从设计。扩展指令、公开绑定和失败合同必须能回到对应的设计章节；章内未定义的新机制不写成种子预期。新增例子沿用已有术语和公开命名规则：入口按[AI救赎](../../design/chapters/04-AI救赎.md#入口函数重组)定位，P/E 名来自真实声明，回执和内部绑定的显示编号按[统一定形](../../design/chapters/08-统一定形.md)确定。派生用例名写它区分的业务观察或拒绝原因，不以当前实现分支、旧预期或修复批次命名。换了公开名字不再是单纯更换局部变量；仅换局部名的等价变体仍核对同一份完整 PERS。

种子正文先确立设计意图，再登记稳定 ID。一个种子可以对应多个真实入口，每个入口包含原例和具名变体，由[端到端清单](../e2e/catalog.yaml)登记。正式用例的主题和种子目录从本区已有路径及 ID 推导，见[测试文件布局](../README.md#登记及文件布局)。先独立推导完整 PERS 或明确拒绝，再按[测试区](../README.md)验收；当前输出和未命中的实现分支都不是确定业务设计或预期的依据。
