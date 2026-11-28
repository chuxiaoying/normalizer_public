# TypeScript 源码与入口覆盖计划

原覆盖盘点：`6815f9dd`；整合验收基线：`d32eb35`（统一 IR 后）。这一轮只验证 **严格 TypeScript 的源码语义如何到达统一 IR**，以及前端入口如何绑定真实参数、组件状态和外部边界。Java 已覆盖的共享求值、整数方程、CASE 定形、数据库关系运算和通用 PERS 序列化，不复制一份 TS 用例。只有 TS 构造会改变进入 IR 的类型、身份、求值时点或结果时，才新建 TS 用例。

设计依据：[符号执行](../design/chapters/01-符号执行.md)、[多重宇宙](../design/chapters/02-多重宇宙.md)、[数学化简](../design/chapters/03-数学化简.md)、[AI救赎](../design/chapters/04-AI救赎.md)、[关系代数](../design/chapters/05-关系代数.md)、[业务至上](../design/chapters/06-业务至上.md)、[PERS登场](../design/chapters/07-PERS登场.md)、[统一定形](../design/chapters/08-统一定形.md)、[场景归一](../design/chapters/09-场景归一.md)。

## 如何验收

1. 每一行先问「Java 的用例为什么不能替代」。若只是相同 IR 的另一个数值或公式，复用已有证据，不计 TS 缺口。若 TS 入口会重新解释语义，用最小的独立输入区分。
2. 合法且设计能推出唯一输出的输入，独立写完整 `expected` PERS。未实现时保留红测；准入禁止或可达的无源码调用才断言相应拒绝和无部分 PERS。尚无已定合同的项目单列待裁决，不擅自发明输出类型或范围。
3. 保留已有关键组合，另加能隔离失败原因的控制用例，但不做全排列。等价写法各自保留来源后断言完整 PERS；真正不同的行为不得合并。同一输入不登记两次。
4. 本表只做追踪，不驱动额外执行。用例必须从种子派生，走唯一正式 CLI。分别报告「义务有证据」「断言合法」「CLI 通过」，不以任一数字代替其他两个。
5. 统一 IR 重构后按最新主干做输入去重、种子核对和定向验证。测试与实现分离；合法红测保留原先独立推导的预期，不改工具追绿。

## 覆盖台账

状态：**已有**＝找到正式用例证据；**本批**＝这批新增（不暗示已有实现通过）；**待补**＝设计清楚，尚缺独立证据；**待核**＝需要先核对正式设计是否给了可断言的合同。名称为用例目录名，`original` 用「场景/入口」区分。对通用内核行为不单独列分母。

| ID | TS 特有的必测差异 | 正式证据或缺口 |
|---|---|---|
| A01 | 压制检查与库推导的 any 不能绕过强类型，未选 helper 同样检查 | 已有：`explicit-any-in-an-unused-function-rejects-the-module`、`an-inferred-library-any-does-not-acquire-a-business-domain`、`imported-helper-cannot-suppress-strict-checking-with-ts-ignore` |
| A02 | 宿主全局和类型别名不能绕过闭合准入，本地同名声明仍可用 | 已有：`ambient-dom-event-type-is-not-an-input-type`、`linked-type-alias-does-not-admit-dom-event`、`local-event-record-is-not-the-dom-type` |
| A03 | npm 依赖及路径逃逸和源码边界；不能用声明文件代替可执行实现 | 已有：`reject-declared-dev-dependency`、`import-cannot-escape-the-project-input`、`relative-declaration-file-is-not-an-executable-helper` |
| A04 | 真实导出、默认导出、本地别名和 type-only 导出，不能靠名字猜 | 已有：`default-export-list-keeps-the-local-declaration-binding`、`root-export-list-selects-the-public-value-binding`、`root-type-only-export-is-not-a-callable-entry` |
| A05 | 官方 `@normalizer/stdlib` 始终按实际绑定识别，包括同名局部对象和跨文件 | 已有：`entry-typescript-standard-binding / normalized / linked-official、linked-shadow、shadowed` |
| A06 | 被引入模块的初始化和副作用不能不执行，也不能假装普通本地声明 | 已有：`imported-executable-initializer-is-not-discarded` |
| V01 | `unknown` 的实际标签决定窄化，断言不做检查；可原样返回或抛出宽值 | 已有：`a-native-literal-match-narrows-that-value`、`an-assertion-is-not-runtime-narrowing`、`wide-input-is-thrown-without-wrapping` |
| V02 | `string|null` 的 `??` 只替换空值，不替换空串 | 本批：`native-nullish-fallback-preserves-empty-text` |
| V03 | 字符串 `||` 返回实际操作数，不返回布尔值、不裁剪空格 | 本批：`native-text-or-returns-the-actual-operand`；消费端已有用例 `noticeRole` |
| V04 | 用可选链读字段，短路产生的缺省由后续 `??` 消费；不能当 0 | 本批：`optional-access-missing-value-is-consumed-by-nullish-fallback` |
| V05 | 解构缺省只在缺值时生效，不替换显式 null | 本批：`defaulted-destructure-does-not-replace-explicit-null`；可发布的可选字段结构见 V10 |
| V06 | TS 声明的记录字段与局部别名分开；解构不制造一个业务入参 | 本批：`aliased-destructure-retains-the-original-record-field` |
| V07 | `as const` 保留字面量键的类型，按已绑定的键取原字段 | 本批：`literal-key-alias-selects-one-declared-record-field` |
| V08 | JS 原始文本严格相等按内容，不套 Java 引用相等；UTF-16 原码元和拼接顺序保留 | 已有：`native-text-equality-observes-content`、`native-text-comparison-preserves-lone-utf16-unit`、`text-concatenation-reversed-native-units-stay-unpaired` |
| V09 | 字面量联合域要保留，不为适配放宽成 string | 已有组合用例：生产 `openSettings`；本批隔离有限状态字段：`literal-union-state-preserves-a-direct-state-copy`。不新增未定义的 PERS 枚举类型 |
| V10 | 区分省略、`undefined` 和 `null`；直接返回或发布可选字段应依独立的类型合同 | 本批：`present-undefined-field-is-not-an-absent-key`；裸 undefined 或可选字段的公开形状仍见 D01 |
| V11 | 记录字面键和方括号键必须与嵌套路径区分，不能按点拆字符串 | 已有：`dotted-key-is-not-a-nested-path`、`exact-bracket-key-through-record-alias` |
| V12 | 真实的数组、元组、Map 和伪装同名记录区分；稀疏数组不能按密集长度解释 | 已有：`sparse-vector-is-not-a-closed-element-list`、`same-named-project-vector-type-is-actually-a-number`、`literal-duplicate-key-replaces-value-in-place` |
| X01 | `&&`、`||` 先算左边，短路时不调无源码方法；符号可达时才中止 | 本批：`false-and-skips-source-less-right-operand`、`true-or-skips-source-less-right-operand`、`symbolic-and-reaches-source-less-right-operand` |
| X02 | 实参先于 helper、按实际顺序求值；未用到的实参也不能删去其效果或失败 | 已有：`a-no-source-argument-is-observed-before-the-outer-call`；跨模块补充证据见 `entry-typescript-project-import`，既有业务种子与诊断检查分开统计 |
| X03 | `||=` 和 `??=` 必须条件性写入；不能只算出相同末态就无条件写回 | 本批：`logical-assignment-only-writes-on-empty-text`、`nullish-assignment-only-writes-on-null` |
| X04 | `?.()` 无接收者时不求调用实参；有接收者时才照原绑定执行 | 本批：`null-optional-call-does-not-evaluate-source-less-argument` |
| X05 | 真正动态的接收者、方法提取后 `this`、闭包捕获同一个绑定，而不是 Java 方法引用 | 已有接收者：`method-name-alone-does-not-bind-this`、`same-method-on-a-distinct-exported-receiver`；本批 `arrow-helper-captures-the-real-method-receiver`、`detached-method-does-not-acquire-the-original-this` |
| X06 | 事件本地 helper 的函数体仍是本地执行，不能被误标 external 或只测内联 | 已有组合用例：生产 `openSettings`；本批 `local-helper-performs-a-real-boolean-state-write`、`direct-boolean-state-write-controls-the-local-helper` |
| X07 | 原生默认形参、展开与 rest 仍按 TS 的绑定和次序；不按 Java 固定签名猜省略值 | 已有准入：`a-defaulted-formal-is-not-a-required-business-input`；本批 `local-default-argument-keeps-explicit-zero`、`tuple-spread-keeps-the-local-function-argument-order` |
| T01 | Promise 调用和等待不是一回事：同一次 Promise 被等两次不发两次请求 | 本批：`awaiting-the-same-promise-twice-reuses-one-receipt` |
| T02 | 同步入口先做同步宿主动作，再启动异步本地函数；入口不返回或等待 Promise | 已有用例：生产 `onEditorKey`；不能用纯异步入口代替 |
| T03 | 跨 await 的同一 P 不变，之前捕获和之后再读的可变 VO 要区分 | 已有：`both-sides-of-await-read-the-same-invariant-today`；本批 `captured-state-and-reread-keep-different-values-across-await` |
| T04 | Promise 拒绝只有明确合同才建模，`catch` 保留真实可观察值，不补假失败 | 已有：`missing-machine-readable-rejection-contract-is-not-inferred-from-prose`、生产 `onLoad/original`；异步未知失败载荷的公开表现单列 D02 |
| T05 | 一个提交含多个 async 操作时，发起、完成、清理的时序不同 | 本批 `start-two-promises-before-awaiting-them-in-reverse-order` |
| F01 | Vue 入口只采宿主实际交付的事件参数，既有 VO 不是新增 P | 已有：`an-optional-host-field-cannot-be-published-as-a-required-input`、`props-cannot-be-recovered-from-its-name` |
| F02 | Vue 生产保留赋值右值和旧状态；两次写入顺序不能互换 | 已有：`replaceNotice`、`toggleDetails`、`state-text-and-parameter-retain-distinct-snapshots` |
| F03 | Vue 消费同步无参；短路或文本条件仍是原表达式，不造 P/S | 已有：`optional-parameter-is-not-a-no-argument-supplier`、`saveDisabled`、`noticeRole` |
| F04 | 写入和读取同一组件真实实例但分别执行；未挂载不生成假取值 | 已有：`chapter-nine-independent-consumption`、`missing-component-observation`；本批 `same-structure-does-not-copy-the-unselected-instance`；未挂载不是一次 supplier 调用，仅在种子注明调用域 |
| F05 | 回调注册不等于回调执行；守卫决定后续实际可观察动作 | 已有：`called-listener-writes-nested-boolean-around-notice`、`a-false-branch-does-not-dispatch-the-registered-callback` |
| R01 | TS 原有集合代码只有能证明密集、纯且有序时才能换为关系表达，不掩盖回调效果 | 已有：`frontend-vo-production--onLoad/original`；后续只补 TS 特有求值次序，通用 SUM/COUNT 和关系定形复用 Java 证据 |
| V13 | `satisfies` 校验实际形状，不在运行时转换，也不放行错误字段 | 本批：`satisfies-checks-shape-without-changing-the-local-value`、`satisfies-does-not-accept-a-field-of-the-wrong-type` |
| V14 | 原生记录展开遵循键覆盖顺序，不能改写被展开的记录 | 本批：`record-spread-uses-the-last-written-key-without-changing-the-operand` |
| D01 | 未经业务约束，对外直接返回 undefined 或发布允许缺席的字段 | 待核：公开结果合同，不能拿 null 或省略 R 代替 |
| D02 | 真正异步外部端口的宽类型拒绝值被应用观察时，载荷从哪次回执取得 | 待核：在独立结果合同明确前保留待裁决；不重复已覆盖的原生 TS `throw unknown` |
| V15 | TS 记录结构兼容不赋予运行时类原型；删除可选自有键不是置 undefined | 本批：`structurally-compatible-record-does-not-acquire-a-class-prototype`、`delete-removes-an-optional-key-instead-of-writing-undefined` |
| X08 | TS 本地运行时表达式可作为 case 标签，不套 JVM 源码阶段的标签检查 | 本批：`switch-case-label-can-be-a-local-runtime-call` |

## 统一 IR 后的定向实测

在 `d32eb35` 对新增 30 例走正式 CLI：10 例通过，其中 3 例为设计要求的拒绝；其余 20 例均在生成 PERS 前返回错误，未出现已生成但不等于预期的 PERS。它们仍是合法红测，不改成「预期拒绝」。代表缺口是独立 TS 模块的可选链、原生空值运算和局部绑定，及前端事件中将 Promise 存入局部变量后再等待。没有重跑全量。
