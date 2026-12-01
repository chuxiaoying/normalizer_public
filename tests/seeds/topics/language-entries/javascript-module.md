# Hello World：TypeScript 模块入口

## 设计意图

检验闭合 TypeScript 模块的标量、只读向量及有序文本 Map 合同。相同纯算术可与 Java 共用规则；稀疏、可变以及不同元素位置有各自的观察合同；Map 中的重复键先按实际覆盖语义求值，不能随便挑其中一个。

本种子选择同一模块中唯一定义且显式导出的 `total` 函数；同名私有函数不能充当导出入口。这是[AI救赎入口重组](../../../../design/chapters/04-AI救赎.md#入口函数重组)中的直接函数入口，用例不对导出对象方法另定限制。交付物是严格 TypeScript 分析副本。原始 JS/JSDoc 只属于预处理输入；`.js`、`.mjs` 和 `.d.ts` 不能直接执行。没有显式、隐式或从调用推断出的 `any`，也不能用注释绕过检查；未被入口调用的辅助函数同样检查。 同一函数重复形参由 TypeScript 编译检查在内核前拒绝；不能把两次绑定的名称悄悄合并。把闭合纯函数换成读取模块级可变状态的函数、依赖多次取值的生成器，或对业务数值做布尔取反，均不是原例的闭合数值合同；不从普通返回值假造生成器完成，也不把数字的真假猜成业务布尔。

只声明 value 参数却返回 `missing + value` 时，missing 没有绑定。严格 TypeScript 在该标识符位置报名称不存在（TS2304），不执行入口、不产出 PERS，也不把未声明名称猜成环境读取。已声明参数、局部别名和捕获仍读取它们实际绑定的槽位。

## 输入原始代码

调用合同限定两个输入为业务数值，不包含字符串拼接或宿主隐式类型转换。 两个 P 都来自调用方传入的必填形参：默认值不能悄悄替调用方补 P，布尔值也不能通过 JS 加法隐式转成数字。

```javascript
/** @param {number} value @param {number} base @returns {number} */
export function total(value, base) { return value + base; }
```

## AI 预处理结果

```diff
diff --git a/src/total.js b/src/total.ts
rename from src/total.js
rename to src/total.ts
--- a/src/total.js
+++ b/src/total.ts
@@ -1,2 +1 @@
-/** @param {number} value @param {number} base @returns {number} */
-export function total(value, base) { return value + base; }
+export function total(value: number, base: number): number { return value + base; }
```

**已交付明确类型。** 从调用合同交付两个数值参数和返回类型，不改计算或观察顺序。

**未使用的可空向量仍保留输入合同。** `total(values: ReadonlyArray<number> | null): number` 的函数体若只返回 `7`，严格类型检查成立，null 和实际向量都正常返回。完整 PERS 的 P 保留 `values: number[]?` 及原参数位置，R 为 `7`，不增加长度读取、环境、动作或异常；依据是 SE-01、RA-11 和 PERS-01。不能为了适配当前实现而删除可空性。

## 归一化最终结果

```yaml
schema: normalizer.pers/1
entry: { function: src/total.ts#total, returns: number }
P:
  parameters:
    value: { position: 0, type: number }
    base: { position: 1, type: number }
R: base + value
```

## 已取得的只读 Vector 长度采用自然域代表

```javascript
/**
 * @param {ReadonlyArray<number>} values
 * @returns {number}
 */
export function choose(values) {
  return values.length > 0 ? 7 : 11;
}
```

```diff
diff --git a/src/vector-case.js b/src/vector-case.ts
rename from src/vector-case.js
rename to src/vector-case.ts
--- a/src/vector-case.js
+++ b/src/vector-case.ts
@@ -1,7 +1,3 @@
-/**
- * @param {ReadonlyArray<number>} values
- * @returns {number}
- */
-export function choose(values) {
+export function choose(values: readonly number[]): number {
   return values.length > 0 ? 7 : 11;
 }
```

**已交付明确类型。** 调用合同声明这是不可空、只读的数值 Vector；只读取有定义的长度，不改成可变数组操作。 因长度是自然数，正长度的补集恰为零。[长度的自然域合同](../../../../design/chapters/05-关系代数.md#ra-11-有序内容与自然数基数)支持这个单点证明；本例在完整 CASE 中用等值守卫表示空分支，两个源码方向得到同一完整 PERS。长度下界也提供三种独立证明：`length >= 0` 恒真，`length !== -1` 恒真（负一不在自然域），`length <= 0` 则恰好等价于 `length === 0`。前两种应折叠返回值，第三种仍保留空与非空两条业务路径，并用同一个「零在前」的 CASE 表达。 同理，`length > -1` 恒真，`length !== 0` 与 `length > 0` 共用同一个完整 CASE。显式一元正号作用于精确整数字面量，例如 `+0`，不改变比较语义；不是对变量或对象做 JS 隐式数值转换。只有读入参自身的 `length` 才取得这项证据，不能把 `values.map.length` 或计算出的索引等其他属性读取当作向量长度。不把普通未知数也当作非负长度。可变的 `Array<number>` 声明也不构成只读向量证据。

```yaml
schema: normalizer.pers/1
entry: { function: src/vector-case.ts#choose, returns: number }
P:
  parameters:
    values: { position: 0, type: 'number[]' }
R: |-
  CASE
    WHEN 0 == LENGTH(values) THEN 11
    ELSE 7
  END
```

## 不可变构造保留元素位置

```javascript
/**
 * @param {boolean} enabled
 * @param {number} left
 * @param {number} right
 * @param {number} fixed
 * @returns {ReadonlyArray<number>}
 */
export function pair(enabled, left, right, fixed) {
  return [enabled ? left : right, fixed];
}
```

```diff
diff --git a/src/vector-construction.js b/src/vector-construction.ts
rename from src/vector-construction.js
rename to src/vector-construction.ts
--- a/src/vector-construction.js
+++ b/src/vector-construction.ts
@@ -1,10 +1,3 @@
-/**
- * @param {boolean} enabled
- * @param {number} left
- * @param {number} right
- * @param {number} fixed
- * @returns {ReadonlyArray<number>}
- */
-export function pair(enabled, left, right, fixed) {
+export function pair(enabled: boolean, left: number, right: number, fixed: number): readonly number[] {
   return [enabled ? left : right, fixed];
 }
```

**已交付明确类型。** 出口是不可变数值内容，不观察对象身份。两个元素及条件都已取得，构造不会抛异常，也不执行外部动作；构造里的 CASE 原位保留，避免复制相同的第二个元素及整个数组构造。

```yaml
schema: normalizer.pers/1
entry: { function: src/vector-construction.ts#pair, returns: 'number[]' }
P:
  parameters:
    enabled: { position: 0, type: bool }
    left: { position: 1, type: number }
    right: { position: 2, type: number }
    fixed: { position: 3, type: number }
R: "[(CASE WHEN enabled THEN left ELSE right END), fixed]"
```

## 有序只读 Map：可空输入只在非空时插入

三个输入都已取得，允许 null。返回值是有序的只读内容，不暴露 JavaScript Map 的可变身份。

```javascript
/**
 * @param {string|null} a
 * @param {string|null} b
 * @param {string|null} c
 * @returns {ReadonlyMap<string, string>}
 */
export function labels(a, b, c) {
  return new Map([
    ...(a === null ? [] : [['a', a]]),
    ...(b === null ? [] : [['b', b]]),
    ...(c === null ? [] : [['c', c]]),
  ]);
}
```

此合同要求一个原生 Map 构造和闭合的字面条目组装。数组返回值不是 Map；可空入参必须由自身的空值判断保护后才插入，不能无条件插入，也不能在该判断下用恰好同名的文本字面量替代入参。

```diff
diff --git a/src/ordered-map.js b/src/ordered-map.ts
rename from src/ordered-map.js
rename to src/ordered-map.ts
--- a/src/ordered-map.js
+++ b/src/ordered-map.ts
@@ -1,13 +1,7 @@
-/**
- * @param {string|null} a
- * @param {string|null} b
- * @param {string|null} c
- * @returns {ReadonlyMap<string, string>}
- */
-export function labels(a, b, c) {
-  return new Map([
-    ...(a === null ? [] : [['a', a]]),
-    ...(b === null ? [] : [['b', b]]),
-    ...(c === null ? [] : [['c', c]]),
+export function labels(a: string | null, b: string | null, c: string | null): ReadonlyMap<string, string> {
+  return new Map<string, string>([
+    ...(a === null ? [] : [['a', a] as const]),
+    ...(b === null ? [] : [['b', b] as const]),
+    ...(c === null ? [] : [['c', c] as const]),
   ]);
 }
```

**已交付明确类型。** 按 a、b、c 决定插入哪些键。省略键不等于把 null 插入 Map。每个结果保留真实的插入顺序，不能对键应用标量交换律；例如文本键 "10" 先于 "2" 插入时，不能按普通 JavaScript 对象的整数键规则重排，空文本也不等同于 null。按[有序映射的构造规则](../../../../design/chapters/08-统一定形.md#cf-12-有序映射按有序成员构造)，每次插入都以之前的映射为基础，所以最外层判断是 c，内部依次是 b、a；这不是对成员换序。以下是八个完整结果域。输出采用首匹配 CASE：例如第二臂到达时已经排除三项全空，因而只检查 b、c 为空就必然证明 a 非空。同理，第四臂到达时，前三臂在 c 为空的域已经排除了 a 或 b 为空，只剩两项均在。后四臂由前三臂和第四臂已排除的 c 为空域取得 c 非空，不重复该条件。每个条件内可交换的合取按共享结构键排序。

```yaml
schema: normalizer.pers/1
entry: { function: src/ordered-map.ts#labels, returns: 'map<text,text>' }
P:
  parameters:
    a: { position: 0, type: 'text?' }
    b: { position: 1, type: 'text?' }
    c: { position: 2, type: 'text?' }
R: |-
  CASE
    WHEN a == null AND b == null AND c == null THEN MAP([])
    WHEN b == null AND c == null THEN MAP([["a", a]])
    WHEN a == null AND c == null THEN MAP([["b", b]])
    WHEN c == null THEN MAP([["a", a], ["b", b]])
    WHEN a == null AND b == null THEN MAP([["c", c]])
    WHEN b == null THEN MAP([["a", a], ["c", c]])
    WHEN a == null THEN MAP([["b", b], ["c", c]])
    ELSE MAP([["a", a], ["b", b], ["c", c]])
  END
```

本例交付的是已确认的原生 Map 构造器、三枚不同的字面量文本键和已取得的可空文本，不凭构造器同名认定自定义对象有相同语义。若同一原生 Map 的输入依次为 `[["a","old"],["b","only"],["a","new"]]`，先按原有覆盖合同构造，规范值为 `MAP([["a","new"],["b","only"]])`：更新 a 的值不移动 a 的位置。若构造成员的求值会读取或产生动作，则仍先按源码执行，不能以最后只留两个键为由跳过较早求值。耗尽定形预算报告未完成，不输出部分 PERS。

模块也可以包含只在类型检查中存在的声明，例如 `type AccountAmount = number` 和引用该别名的 `interface AuditShape`。它们不执行、不新增 P/E/S，也不改变原数值入口的 R；类型声明仍须通过源码的类型检查。

同长度的两条向量若在两个位置都不同，例如 `enabled ? [left, fixed] : [right, left]`，应保留一个外层 CASE，不能把同一次判断复制到两个槽。反之，`[enabled ? left : right, !enabled ? right : fixed]` 的两次判断使用互补守卫，必须按同一次真假决定取值：真得到 `[left, fixed]`，假得到 `[right, right]`。当槽内是已取得数值的纯运算时也可用同一证明；换成独立守卫则不能合成同一决定。

已知布尔守卫直接执行：把首槽守卫写成 `!false` 或 `!true`，R 分别是 `[left, fixed]` 和 `[right, fixed]`，已声明的入口参数仍留在 P。布尔字面量不是数字或宿主真值转换。

**布尔插入对照**　若改由已取得的 `p`、`q` 依次控制常量成员 `["a", "A"]`、`["b", "B"]`，则根据 [CF-12](../../../../design/chapters/08-统一定形.md#cf-12-有序映射按有序成员构造)保留每个映射的成员顺序，根据 [CF-11](../../../../design/chapters/08-统一定形.md#cf-11-纯布尔-case-从有效域选形)选 CASE：`WHEN p AND q THEN MAP([["a","A"],["b","B"]]) WHEN p THEN MAP([["a","A"]]) WHEN q THEN MAP([["b","B"]]) ELSE MAP([])`。原例的文本空值检查不属于以总布尔入参构造守卫的合同，不套用这条换序。

**向量槽内的精确运算。** `[enabled ? left + 1 : right + 2, fixed * 2]` 的第一槽保留选择，第二槽按已取得的 `fixed` 乘 2，不因为乘法处在数组字面量中就失去类型。若两个槽都由同一个 `enabled && ready`，或由同一个 `left < right` 决定，而且两臂只使用纯数值运算，则提升为一个外层 CASE；守卫只出现一次，向量内仍保留各槽的原顺序。

八个键若共享少数非空条件，仍按实际独立条件求值，不按键的个数提前截断。若改成八个各自独立的可空入参，矩阵展开可能耗尽预算。这是合法的只读 Map 输入；分析未完成时不丢掉后面的键，不要求改写正确的输入，也不交付部分 PERS。

原生 Map 的纯文本字面量条目不需要凭空加非空守卫。若前两项是 `["a", "old"]`、`["b", "only"]`，第三项只在替换文本非空时再写 `a`，两条路径上的 `a` 都留在第一个位置；差别只在它的值。键和值中的孤立 UTF-16 代理项按原数值保留。重复的同一代理项键照常覆盖，不等同于普通键或替换字符。

### 集合载体的身份来自实际类型

工程若自行声明 `type ReadonlyArray<T> = number` 或 `type ReadonlyMap<K,V> = number`，入口标注虽然碰巧采用标准库名字，实际入参和返回仍是 `number`。反过来，`type Values = ReadonlyArray<number>` 确实解析到标准库数组时，可保留 `number[]` 和其 `LENGTH`；`type Labels = ReadonlyMap<string,string>` 指向标准库类型时，可保留有序映射的完整值。归一化不靠名字猜类型，也不把工程内同名声明替换成标准库。

若工程的 `ReadonlyArray<T>` 实际声明了一个 `length: T` 字段，实参 `T = number` 后，它是有一个数值字段的具名记录。返回该字段的结果是 `value.length`，不是 `LENGTH(value)`；判断它小于零也不能借用真实数组的非负长度事实。按[比较的定形规则](../../../../design/chapters/08-统一定形.md#cf-08-二分的比较基准)，字面量比字段取值少一次运算，所以把 `value.length < 0` 写成 `0 > value.length`，而不是化成 false。

### 原生文本比较保留内容和可空分支

严格 TypeScript 的 `mode === "pickup"` 比较的是文本内容，不是对象身份。文本中孤立的 UTF-16 代理项保持原样，不用替换字符替代。若入口接收 `string | null`，`value === null ? "fallback" : value` 只在匹配 `null` 时返回兜底；空字符串仍返回原值。改成 `null !== value ? value : "fallback"` 也得到同一 CASE。窄化只适用于这次受检的绑定，不保证另一个可空输入也是文本。这些都是原生表达式，无需预处理为别的语言或标准库调用。

声明返回可空文本时，文本臂和 `null` 臂一起归到 `text?`。例如 `enabled ? "ready" : null` 和 `!enabled ? null : "ready"` 得到同一个 CASE。若是 `value === null ? null : value`，两臂其实都保留同一个入参，可以直接返回 `value`；若另一路是不同的绑定，就不能这样合并。恒定返回 `null` 仍是正常完成，PERS 明确写 `R: 'null'`，不是省略 R。

### 原生文本拼接保留操作数顺序

两个操作数都已知为非空文本时，`suffix + prefix` 按原顺序拼接，不按参数名重排。两个文本常量也按原顺序折叠：`"上海" + "账单"` 得到 `"上海账单"`。如果两条路径分别拼接不同前缀，就保留各自选中的结果，例如 `CASE WHEN pickup THEN "门店：" + value ELSE "送达：" + value END`。这与[等价候选的准入](../../../../design/chapters/08-统一定形.md#cf-01-等价候选的准入)一致：数值加法的交换规则不适用于文本拼接。

拼接也保留原生文本的全部码元。高代理项 `\uD800` 在低代理项 `\uDC00` 前组成 U+10000；反过来仍是两个未配对的码元。不能把任一个孤立码元改成替换字符，也不能为了合成字符而调换顺序。

### 入口参数可以是具名记录

若 `Quote` 声明了必填的 `amount: number` 和 `fee: number`，`total(input: Quote)` 在 P 中仍是一个 `Quote` 参数，不拆成两个入口参数。PERS 的 `types.Quote.fields` 保留两个字段，`return input.fee + input.amount` 归到 `input.amount + input.fee`；这两个字段都来自同一个 P，不产生 E 或 S。字段 `label: string | null` 则保留为必填的 `text?` 字段，值可能为 null 不等于字段可缺省。

记录嵌套时也要保留每一段来源路径。若 `Quote` 的 `current` 和 `previous` 都是 `Price`，PERS 只定义一次 `Price`，但 `input.current.amount` 与 `input.previous.amount` 是两个不同的字段取值。两者相减保留原顺序，不能因为同为 `Price.amount` 而化成 0。

若 `Quote` 只声明 `amount: number`，读取 `input.missing` 必须在该字段位置报告 TS2339，不执行入口、不生成 PERS。字段名与完整参数路径须先有静态绑定，不能进入内核后再为未知字段补类型；依据是 AI-11。


## TS 原生表达的区分性变体

这些输入已经是强类型且闭合的 TypeScript。原样交付，不把它们改写成其他写法来适配当前实现。

- **空值与实际操作数。** `value: string | null` 的 `value ?? "fallback"` 只在 null 路径选兜底；空字符串仍是实参。另一个入口的 `value: string` 用 `value || "fallback"`，只有空字符串选兜底，其他值（包括一个空格）仍返回原操作数，不返回布尔值。缺少记录时，`row?.amount ?? 2` 取 2；存在记录时取字段值。
- **解构和属性检查。** 对完整记录的 `const { amount: charged } = input` 保持原字段身份，不产生新 P；`const key = "amount" as const; input[key]` 绑定为同一字段。传入 `{ value: string | null }` 时，`const { value = "fallback" } = input` 不替换显式 null。将已取得的普通记录展开再写同名键（`{ ...input, amount: 4 }`）时，结果的 amount 为 4，原记录不被修改。已取得对象的键存在性不能凭值判断：`"memo" in {memo: undefined}` 为真，同一测试在空对象上为假。该用例只返回布尔，不约定裸 undefined 的 PERS 形状。
- **类型检查与运行时分开。** `satisfies` 核对实际构造的记录是否满足声明，成功时不转换数据：值 4 仍为 4。将值改为文本时，应在源码静态检查阶段拒绝，不把 `satisfies` 当成跳过检查的断言。
- **参数绑定和调用次序。** 当本地函数的参数缺省为 5，`amount(undefined) + amount(0)` 得 5，不把显式 0 改为缺省。对 `[a,b] as const` 执行 `first(...pair)` 给本地函数绑定先 a 后 b，返回第一参数时仍是 a。提取声明了 `this` 约束的对象方法后裸调，失去原接收实例，严格 TS 检查应拒绝。
- **可选调用的实参。** 接收者是已由本地函数正常返回的 null 时，`selectCallback()?.(text.trim()) ?? 2` 不求右边实参，直接返回 2。库的方法不能凭名字执行，但不可达的方法调用也不能提前使这一入口失败。

### TS 值身份和原生分支的补充

- **类型兼容不是原型身份。** 普通对象有与 `Participant` 相同的公开字段，因此可赋给声明为 `Participant` 的变量；但它没有构造器原型，`instanceof Participant` 仍为 false。不因静态结构兼容而伪造对象身份。
- **删除不是置空。** 在本地普通记录上删除可选字段 memo 后，`"memo" in record` 为 false；不能翻译成把该字段写成 undefined 而保留键。
- **case 标签允许在运行时求值。** `switch (2)` 的标签 `case label()` 是闭合的本地调用；它返回 2，进入匹配分支，返回 `"matched"`。不套 Java 的编译期标签限制。

**可选调用只执行实际取得的闭包。** 辅助函数声明返回可空函数时，返回的闭包可持有辅助函数的已取得参数。以返回 `value => seed - value` 为例，入口传入的 `seed` 是闭包捕获值，实际调用的 `value` 是另一个值；合并结果仍是 `seed - value`。闭包存在时不求值 `??` 的后备表达式，但可选调用仍先求值各实参，即使闭包不使用它。闭包为空时跳过实参，执行后备。只有真的走到未声明且无源码的 `text.trim()` 调用时才中止，没有部分 PERS。

要区分两层参数。构造候选函数的辅助调用本身一定先求值，包括它的参数；辅助函数随后返回 null，也不能跳过已发生的求值或失败。本地直接绑定的闭包也经同一可选调用边界，不把明确存在的闭包替换成后备。

条件在构造闭包处未知时，先保留实际取得的是哪一个引用。若 `enabled` 为真才构造 `value => seed - value`，假臂没有闭包而返回 2；只取反并换两臂，完整 PERS 相同。如果两臂都构造独立闭包，不因它们的签名相同就合并闭包身份，选择之后只调用实际那一个。入口已有路径条件也可证明选中的是空值，此时不求值可选调用的实参。

## 交付边界：不留下 npm 包依赖

[第四章的零包依赖](../../../../design/chapters/04-AI救赎.md#零包依赖)在执行源码前检查。对同一份闭合的 `total`，运行、可选、同伴依赖或显式打包包名即使未被引用，仍阻止交付。反过来，所有依赖栏为空时可以保留包名和版本；表示打包全部已声明依赖的布尔开关不凭空引入包。合法清单下，入口和 PERS 与原例相同。

清单必须确实能核对；package.json 不是可解析的对象、依赖栏类型不合法时，不把读不懂的值当成「没有依赖」。

### 布尔值作为原生文本拼接的一项

纯净 TypeScript 原样交付。已声明为 `boolean` 的 `enabled` 放在 `"done:" + enabled` 的右边，结果是 `CASE WHEN enabled THEN "done:true" ELSE "done:false" END`；写成 `enabled + ":done"` 则得到不同的两条文本。这里是把已经取得的布尔值显示为文本，不是把布尔转成数值参与加法，也不是将任意对象转成文本。

模板 `` `[${enabled}|${"ready"}]` `` 同样是原生文本表达式，依次取插值并保留头部、中段和尾部，输出 `CASE WHEN enabled THEN "[true|ready]" ELSE "[false|ready]" END`。插入项里的条件照常执行，例如 `!` 作用在明确的布尔值上。源码转义应先还原成实际文本码元；静态段里的高代理项与紧随其后的低代理项可以组成一个码点。若某次取值不能正常完成，不取得后续插入项。

**可空文本原样交付。** TypeScript 已明确声明为 `string | null` 时，若加法至少有一个确定的文本操作数，原生运算显示的是文字 `"null"`，不是结果里的空值，也不等于空字符串。`"[" + null + "]"` 得 `"[null]"`；若模板里的值在 `""` 与 null 间选择，则这两个分支分别得到 `"[]"` 与 `"[null]"`。模板每个插入项只取得一次，仍按原顺序求值。

单项模板 `` `${label}` `` 与 `label + ""` 都先保留真正的 null 显示，然后才可删掉空文本恒等元。R 是 `CASE WHEN label == null THEN "null" ELSE label END`。对非空文本前缀，`prefix + label` 保留该前缀在左，倒写则保留在右；不能借用数值加法的交换方式，也不把两个不保证是字符串的值强行当成文本拼接。

### 纯净 TypeScript 的原生异常消息

```ts
export function total(code: number, message: string): number {
  if (code === 0) throw new Error(message);
  return code;
}
```

**原样通过。** R 仍是 `code`，只在正常完成时成立。`code == 0` 的完成是原生 `Error`，载荷是那次实际取得的 `message`。若源码传入 `"bad:" + message`，载荷保留按源顺序取得的文本拼接；传入常量文本则保留常量本身。不把工程内同名声明误认成平台构造器。

### 原生表达式语句只丢掉值，不跳过求值

```ts
export function total(value: number): number {
    value + 1;
    return value;
}
```

**原样通过。** 无论是算术、读局部变量还是可空文本模板，作为语句写出的表达式按原本规则求值；只有最后的值不成为 R。因而 `false && text.trim() === "available"` 不会碰不可读的库调用，但直接写 `text.trim() + "!"` 就必须能取得调用值。该调用落在真实可达路径且没有可见合同，即使结果不被使用，也必须诚实拒绝而不是偷偷删除。

**本地函数保留自己的执行帧。** 若 `requirePass(value)` 在零值处抛出原生 `TypeError("zero")`，调用方即使写的是丢弃结果的 `requirePass(value) + 1;`，仍会保留该异常；若调用在 `enabled` 分支里，异常还受 `enabled` 保护。成功时只继续调用方的后续语句。辅助函数里的局部变量、分支及返回不被替换成调用方的表达式；默认参数也必须先取得，若默认值的调用先失败则不进入函数体。

**构造顺序对照**　只读值不会暴露容器身份，但其元素仍按源码依次求值。若第一个元素可能失败，第二个元素的时钟读取只在首项成功域取得；如果调换两项，取时先发生，随后失败也不能擦掉它。任一项永远失败时不交付 R；两个各自成功取得的时钟值仍以两个不同回执占据各自的元素位置。

**数值域对照**　TypeScript 的 `number` 交付为精确业务数，而不是「已证明为整数」。`x > 0 && x < 1` 在 `x = 0.5` 时为真；`2 * x === 3` 也有精确解，不能借用 Java 整数入参的整除性把这两式化成假。按[业务至上的精确数合同](../../../../design/chapters/06-业务至上.md#bf-02-业务数值的精确合同)，`0.1 + 0.2` 为 `0.3`，只读数值向量也保留每一项的精确小数。向量的长度仍由它的内容数决定，其自然数性质与元素是否为整数无关。

**精确小数边界**　同一个已取得的 `x: number`，两条比较可以按精确数轴求交。 `x >= 0.5 && x <= 0.50` 只留下 `x == 0.5`；任意一端不包含该点，交集便为空。 `x < 0.5 || x > 0.5` 只排除这一点；含上任一侧等号则覆盖全部取值。若端点相距再小但仍不相等，中间仍有其他精确数，不能按整数的后继规则合并。另一参数的独立布尔条件必须保留。若不可能的域内有时钟调用，它不会发生；已经执行的调用不因最终布尔表达式变简单而消失。

**向量长度和槽位的证明分开。** 已取得只读向量的长度是非负整数，`length < 0.25` 只包含空向量，`length >= 0.75` 是其补集；长度既不等于负数，也不等于非整数。两支向量若共享同一个依赖独立条件的已取得值，只把另一个不同的槽写成 CASE，公共槽仍保留自己的条件。两个不同槽上的小数比较若恰好互补，可以共享一个选择器，槽位和真假分支仍要对应。

**不搬动取得，只减少输出表达式。** 先无条件取得时钟值 `first`；仅当 `flag` 为真再取第二次。两条 return 分别写 `[first, second]`、`[first, first]`，与先用同一条件得到第二槽再构造向量，输出应相同。第一槽已取得，可以提到向量的公共位置；第二槽仍只在原条件中引用第二次取得，两条时钟记录的身份、先后和守卫保持不变。

**外部回执也保留公共槽位。** 声明真实的 `@N external` 端口 `reports.read()`，由异步入口先等待一次回执，再按 enabled 返回 `[count, 1]` 或 `[count, 2]`。端口不声明失败时，S 只有这一次调用，回执绑定 `$e_0`；标量 `number` 回执的 R 为 `[$e_0, (CASE WHEN enabled THEN 1 ELSE 2 END)]`。若回执为已声明的 `Reply {count: number}`，S 返回 Reply、types 声明 count，R 为 `[$e_0.count, (CASE WHEN enabled THEN 1 ELSE 2 END)]`。两份 P 都只有 enabled，端口不改作入参，回执也不在 E 重复声明。公共值在两条正常路径均已取得，不因它是小数或记录字段而复制整个向量；这也不授权把取得挪入分支或重调端口。

**原生 `??` 独立验证取得顺序。** 假设已取得 `memo`，右侧函数会读一次时钟并返回固定文本，只在 memo 为 null 时才有这一笔 E。当左侧本身由一个读时钟并返回 memo 的函数取得时，先无条件记录左侧那一次，再条件记录右侧那一次。不能把空串当成 null，也不能因为比较和返回都用到 memo 而再次调用左侧。

只读记录的文本叶子按已声明的完整 P 路径取值：非空文本保持原值，可空文本只在 null 时使用 `??` 的后备。两个记录下同名叶子不是同一值，不借别的路径的非空合同，也不增加 E 或 S。

在两条路径上构造局部记录后，沿真正选中的对象读字段；嵌套记录也保留每一段选择。普通点号和同名字符串下标遵守同一取值合同。可选字段的后备只覆盖没有接收者的路径；构造记录时发生的时钟取得仍保留原守卫，后续读字段不能重放它。

**选择中的调用仍有自己的完成域。** 回调已知存在时只取得调用参数，已知不存在时只取得后备；有多个可能的回调时先保留选中的闭包和各自捕获。参数或后备抛出的失败只作用于实际执行该表达式的路径。普通条件值与原生 `??` 也相同：一臂抛出，另一臂仍正常完成；抛出臂没有 R，不能拿临时空值填进结果公式。

**固定元组展开成记录。** `[base, fee] as const` 的两个位置都有值。用 `{ ...components }` 复制时，记录自己的键 `"0"`、`"1"` 分别保存这两个值，读出相加得 `base + fee`。不把元组换成开放的动态集合，也不在预处理中替内核算出结果。

**记录构造失败时不执行解构默认值。** 如果记录字段的初始化调用无条件抛出 `TypeError("unavailable")`，构造该记录不会正常完成；随后对字段的解构、缺省值和返回都不执行。完整 PERS 只保留原异常及载荷，没有正常 R，也不虚构默认值。

**字符串展开到可选回调。** 一个返回值恒为 `1` 的闭合回调由辅助函数取得，其公开调用签名允许字符串剩余参数；入口执行 `select()?.(...text) ?? 2`。字符串按原语言迭代并作为实参传入，空字符串也能正常调用该回调。回调不读取参数，所以对任意文本完整 PERS 均保留入口参数并返回 `1`；不能因展开源是字符串而拒绝，也不能把空字符串当作缺少回调。

**数值元组展开到可选回调。** 已取得的 `[a, b] as const` 按位置展开给确定存在的双参数加法回调；完整 PERS 的返回为 `a + b`，既不交换传参位置，也不使用缺省值。

**文本元组展开。** 将 `["x"] as const` 展开到接收一个文本的辅助函数，函数原样返回该参数，再与 `"x"` 比较，完整结果为 true。文本元组是合法输入，不能因为当前数值向量的内部载体不支持文本就拒绝源码。

**外层路径限定可选调用。** 入口在 `enabled` 为假时提前返回 3；为真时，取得的可选回调按 `prefer` 选择两个不同的闭包，分别对 10 加 1 或加 2。后备值 4 在此路径不可达。两项布尔参数仍都属于 P，完整结果按实际取得的闭包返回 11 或 12，不重新判断或合并闭包身份。
