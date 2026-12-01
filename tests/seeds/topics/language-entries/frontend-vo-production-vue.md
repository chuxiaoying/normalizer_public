# Hello World：Vue VO 生产归一化

## 设计意图

变化轴是事件入参、跨 await 的读取、条件调用和有序状态写入。today 取自入口且两次读取相同；回执、可变状态和宿主不同入口的字段不能借用这条不变量。

准备模块和独立 TypeScript 共用严格检查。显式、隐式或由库声明推导的 `any` 都不能交付，包括未调用的辅助函数和未使用的声明；禁止关闭或压制检查的编译注释。已经证明的关系指令初始化只补足其实际赋值证据，不豁免其他类型检查。

分析交付的声明不是装饰：普通说明注释不改变源合同或 PERS。等待端口必须有可解析的正常返回类型；有声明的失败才建立外部异常路径；本次调用的两个业务输入是具名必填形参。关系动作只能给当前块中可写的局部变量赋值，不能改写 const。无效准备输入在模拟执行前拒绝，不发布部分 PERS。

## 输入原始代码

入口是一个页面实例的 `onLoad()`。观察从它记录账户、开启加载状态开始，到两次外部请求成功并写入应付金额，或某次请求失败、清理状态并传播异常为止。模板展示和 `onMounted` 注册均在这次函数调用之外。本例两个请求返回独立的普通业务数据值，返回后不会被外部继续修改；字段读取没有 getter 副作用。

```vue
<template>
  <section v-if="arrears.status.ready">
    <strong>{{ arrears.summary.payable }}</strong>
  </section>
  <p v-else-if="arrears.status.loading">Loading</p>
  <p v-else-if="arrears.status.failed">Failed</p>
</template>

<script setup lang="ts">
import { onMounted, reactive } from "vue"

type BillRow = {
  accountId: number
  dueDate: number
  amount: number
  waivedAmount: number
  priority: number
}

type Profile = {
  accountId: number
  minPriority: number
  quota: number
}

class ProfileFetchError extends Error {}
class BillQueryError extends Error {}

const arrears = reactive({
  loadedAccountId: 0,
  status: {
    loading: false,
    ready: false,
    failed: false,
  },
  summary: {
    payable: 0,
  },
})

const props = defineProps<{
  accountId: number
  today: number
}>()

interface ProfileClient {
  /** rejects with ProfileFetchError */
  fetchProfile(accountId: number): Promise<Profile>
}

interface ArrearsClient {
  /** rejects with BillQueryError */
  queryOpenBills(accountId: number): Promise<BillRow[]>
}

declare const profileClient: ProfileClient
declare const arrearsClient: ArrearsClient

async function onLoad() {
  const todayAtEntry = props.today
  arrears.loadedAccountId = props.accountId
  arrears.status.loading = true

  try {
    const profile = await profileClient.fetchProfile(props.accountId)
    const rows = await arrearsClient.queryOpenBills(profile.accountId)

    const total = rows
      .filter(row => row.dueDate <= todayAtEntry)
      .filter(row => row.priority >= profile.minPriority)
      .map(row => row.amount - row.waivedAmount)
      .filter(netAmount => netAmount > 0)
      .reduce((sum, netAmount) => sum + netAmount, 0)

    arrears.status.loading = false
    arrears.summary.payable = total > profile.quota ? profile.quota : total
    arrears.status.ready = true
  } catch (error) {
    arrears.status.loading = false
    arrears.status.failed = true
    arrears.status.ready = false
    throw error
  }
}

// onLoad is the scenario entry. This call is lifecycle wiring outside that entry.
onMounted(() => onLoad())
</script>
```

## AI 预处理结果

以下 diff 的输入是上面完整的 `ArrearsPage.vue`，输出是严格 TypeScript 分析模块 `ArrearsPage.ts`。导出 `onLoad`，将宿主本次交付的账户和日期写成类型明确的形参；去掉本次入口之外的模板和生命周期注册。

```diff
diff --git a/src/ArrearsPage.vue b/src/ArrearsPage.ts
rename from src/ArrearsPage.vue
rename to src/ArrearsPage.ts
--- a/src/ArrearsPage.vue
+++ b/src/ArrearsPage.ts
@@ -1,88 +1,74 @@
-<template>
-  <section v-if="arrears.status.ready">
-    <strong>{{ arrears.summary.payable }}</strong>
-  </section>
-  <p v-else-if="arrears.status.loading">Loading</p>
-  <p v-else-if="arrears.status.failed">Failed</p>
-</template>
-
-<script setup lang="ts">
-import { onMounted, reactive } from "vue"
-
 type BillRow = {
   accountId: number
   dueDate: number
   amount: number
   waivedAmount: number
   priority: number
 }

 type Profile = {
   accountId: number
   minPriority: number
   quota: number
 }

 class ProfileFetchError extends Error {}
 class BillQueryError extends Error {}

-const arrears = reactive({
+/** @N entryState */
+const arrears = {
   loadedAccountId: 0,
   status: {
     loading: false,
     ready: false,
     failed: false,
   },
   summary: {
     payable: 0,
   },
-})
-
-const props = defineProps<{
-  accountId: number
-  today: number
-}>()
+}

 interface ProfileClient {
-  /** rejects with ProfileFetchError */
+  /** @N rejects ProfileFetchError */
   fetchProfile(accountId: number): Promise<Profile>
 }

 interface ArrearsClient {
-  /** rejects with BillQueryError */
+  /** @N rejects BillQueryError */
   queryOpenBills(accountId: number): Promise<BillRow[]>
 }

+/** @N external */
 declare const profileClient: ProfileClient
+/** @N external */
 declare const arrearsClient: ArrearsClient

-async function onLoad() {
-  const todayAtEntry = props.today
-  arrears.loadedAccountId = props.accountId
+export async function onLoad(accountId: number, today: number): Promise<void> {
+  const todayAtEntry = today
+  arrears.loadedAccountId = accountId
   arrears.status.loading = true

   try {
-    const profile = await profileClient.fetchProfile(props.accountId)
+    const profile = await profileClient.fetchProfile(accountId)
     const rows = await arrearsClient.queryOpenBills(profile.accountId)

-    const total = rows
-      .filter(row => row.dueDate <= todayAtEntry)
-      .filter(row => row.priority >= profile.minPriority)
-      .map(row => row.amount - row.waivedAmount)
-      .filter(netAmount => netAmount > 0)
-      .reduce((sum, netAmount) => sum + netAmount, 0)
+    let total: number
+    /* @normalizer-ir
+       total = sum from rows as row
+         where row.dueDate <= todayAtEntry
+           and row.priority >= profile.minPriority
+         let netAmount = row.amount - row.waivedAmount
+         where netAmount > 0
+         yield netAmount
+    */

     arrears.status.loading = false
     arrears.summary.payable = total > profile.quota ? profile.quota : total
     arrears.status.ready = true
   } catch (error) {
     arrears.status.loading = false
     arrears.status.failed = true
     arrears.status.ready = false
     throw error
   }
 }
-
-// onLoad is the scenario entry. This call is lifecycle wiring outside that entry.
-onMounted(() => onLoad())
-</script>
```

`@N entryState` 标明 `arrears` 属于已创建的页面实例。本次入口开始时，宿主交付账户和日期；形参 `accountId` 和 `today` 是本次调用的 P。源码在首次等待前把日期存入 `todayAtEntry`，等待后的筛选只读该局部值。若原入口在等待后重新观察可变的宿主状态，不能把那次观察提前或当作同一个 P。

两个 `@N external` 声明标记实际端口。源场景已有闭合的完成合同：`profileClient.fetchProfile` 成功返回 `Profile`、失败为 `ProfileFetchError`；`arrearsClient.queryOpenBills` 成功返回 `BillRow[]`、失败为 `BillQueryError`。分析副本用方法上的 `@N rejects ErrorType` 交付这份已核实的失败合同，本例的两个失败类型都可解析到随项目交付的异常类。仅凭 TypeScript 的 `Promise<T>` 签名不能推知拒绝类型，普通说明注释也不建立失败路径。

惰性条件的任一分支也可以引用这类调用不变量。归一化结果只选择真实分支的值：两个分支若引用同一个 P，结果就是该入参本身；等待后的直接读取与等待前保存的局部别名等价。读取 P 不产生新的 E 或 S，也不改变写入、调用和等待的顺序。该式只对已声明为调用不变量的 P 成立，不允许提前观察可变状态、外部回执或执行分支中的外部调用。

集合链在原处改写为局部聚合。该表达以行字段与筛选期间读取的输入稳定、读取无可观察副作用为前提；若 getter 的调用次序可被观察，仍须保留原链分阶段读取的顺序。

**预处理要点**：框架预处理必须交付工程真正能承接的业务入口。去掉框架外壳之后，仍要为工程不能推导的集合语义建立明确交接；转换载体时保留等待关系与成功、失败路径。

集合局部替换的共性见[关系聚合案例](../loops-and-termination/java-loop-fold.md)；状态主动标记的共性见[参数与状态同名案例](../basic-contracts/java-name-collision.md)。

## 归一化最终结果

以下为 `onLoad` 的目标 PERS。严格 TypeScript 将金额、日期和账户编号声明为 `number`，这些字段在 PERS 中保留同一数值类型。P 保留导出函数的两个形参，`position` 表示签名顺序；`accountId` 是首次等待前读取的账户；`today` 是本次调用绑定的业务输入，等待前后相同。新日期只能作为下一次调用的输入。这里的约定不适用于可变的宿主状态或外部观察。`$e_0` 与 `$e_1` 分别绑定本例两个端口返回的业务值。

~~~yaml
schema: normalizer.pers/1

types:
  Profile:
    fields:
      accountId: number
      minPriority: number
      quota: number
  BillRow:
    fields:
      accountId: number
      dueDate: number
      amount: number
      waivedAmount: number
      priority: number

entry:
  function: src/ArrearsPage.ts#onLoad
  returns: void

P:
  parameters:
    accountId:
      position: 0
      type: number
    today:
      position: 1
      type: number

E:
  arrears:
    kind: state
    source: src/ArrearsPage.ts#arrears
    fields:
      loadedAccountId: number
      status:
        loading: bool
        ready: bool
        failed: bool
      summary:
        payable: number

S:
  - write:
      target: arrears.loadedAccountId
      value: accountId

  - write:
      target: arrears.status.loading
      value: true

  - call:
      external: src/ArrearsPage.ts#profileClient.fetchProfile
      args:
        - accountId
      returns: Profile
      result: $e_0

  - call:
      external: src/ArrearsPage.ts#arrearsClient.queryOpenBills
      args:
        - $e_0.accountId
      returns: BillRow[]
      result: $e_1
      when: completion.is_return($e_0)

  - write:
      target: arrears.status.loading
      value: false

  - write:
      target: arrears.summary.payable
      value: |-
        CASE
          WHEN $e_0.quota > COALESCE(
            SUM(
              SELECT row.amount - row.waivedAmount
              FROM $e_1 AS row
              WHERE today >= row.dueDate
                AND row.amount > row.waivedAmount
                AND $e_0.minPriority <= row.priority
            ),
            0
          ) THEN COALESCE(
            SUM(
              SELECT row.amount - row.waivedAmount
              FROM $e_1 AS row
              WHERE today >= row.dueDate
                AND row.amount > row.waivedAmount
                AND $e_0.minPriority <= row.priority
            ),
            0
          )
          ELSE $e_0.quota
        END
      when: |-
        CASE
          WHEN completion.is_return($e_0) THEN completion.is_return($e_1)
          ELSE false
        END

  - write:
      target: arrears.status.ready
      value: true
      when: |-
        CASE
          WHEN completion.is_return($e_0) THEN completion.is_return($e_1)
          ELSE false
        END

  - write:
      target: arrears.status.failed
      value: true
      when: |-
        CASE
          WHEN completion.is_return($e_0) THEN completion.is_throw($e_1, BillQueryError)
          ELSE true
        END

  - write:
      target: arrears.status.ready
      value: false
      when: |-
        CASE
          WHEN completion.is_return($e_0) THEN completion.is_throw($e_1, BillQueryError)
          ELSE true
        END

R: void

throws:
  - type: BillQueryError
    when: |-
      CASE
        WHEN completion.is_return($e_0) THEN completion.is_throw($e_1, BillQueryError)
        ELSE false
      END
  - type: ProfileFetchError
    when: completion.is_throw($e_0, ProfileFetchError)
~~~

应付金额在两个回执都已正常取得的域内取合计与额度的较小值。此例的业务合同约定回执中的额度与账单金额为有限、精确的业务数值，合计也在该数值域内；不包含 NaN、无穷或可观察的有符号零。这不是仅凭 TypeScript 的 `number` 推断。相等时两臂无区别；同成本的严格 CASE 由共享比较器选 `>`，不改变任何调用条件。

第 2 次调用只在第 1 次调用成功时发出。第 1 次失败时直接进入失败路径，不读取未取得的第 2 次回执；成功路径同样先检查第 1 次是否完成。

**失败声明的对照。** 若合同只声明第一个端口的成功类型，并从分析副本移除它的 `@N rejects ProfileFetchError`，按 [AI-09](../../../../design/chapters/04-AI救赎.md#ai-09-外部异常须显式声明)两次调用仍保留。第一个端口在所建模的域内正常完成，第二次调用不再需要第一笔的成功守卫，但仍用第一笔回执的账户号。成功写入由第二笔正常完成保护；失败清理和顶层异常只剩第二笔的 `BillQueryError`。清理后原样重抛，不把错误换成另一种值。若只删分析副本的标记却丢掉了原业务合同明确需要观察的失败，这不是等价预处理。

**PERS 验收要点**：一次页面动作的成果要由状态变化、外部交互和完成结果共同表达。返回 `void` 不等于没有业务输出；产出源码或局部计算公式，也不能代替完整动作的归一化结果。

入口与输入声明的共性见[基础案例](../expression-simplification/java-static.md)，业务类型的共性见[对象案例](../objects-and-types/java-static-object.md)。

**读取状态的时点。** 如果事件先令 `before = arrears.total`，再写 `arrears.total = before + delta`，`before` 仍代表入口旧值，而随后的 `arrears.total` 读取应取得新值。依次将旧值和新值写入两个独立字段时，两个写入的值不能合并或都退回入口快照。

若已取得的状态字段是布尔值，也可以用它决定随后写入的值：`arrears.total = arrears.ready ? delta : 0` 的守卫来自入口状态，不把初始化中的 false 当成此入口测试的真实值。

文本遵守同一个取得合同：将入口参数 `next` 写给标题后，把此前取得的 `caption` 写入历史字段，不能改写成刚取得的参数。声明为 `string | null` 的状态字段被复制时，保留原值及其可空性，不发明空字符串缺省。
## 同步页面事件保留原完成方式

[第九章的 `addOne`](../../../../design/chapters/09-场景归一.md#前端生产把事件还原为应用的一次调用)不需要改成 `async`，也不用把 `+=` 改写成别的原生语法。它先从 E 取得当前 `draft.units`，写入 `1 + draft.units`，再写 `draft.ready = true`。本次入口正常返回 `void`。同一模块的 `cardUnits` 是独立消费入口，不把两次调用拼接，也不假定消费前已经执行过这个事件。


## 独立变体：原生事件与有序动作

- **替换提示。** 点击「保存成功」后，原处理器 `replaceNotice()` 先把已有的错误提示写成 `""`，再把已有的状态提示写成 `"已保存"`。两笔都是有值的文本写入，按源码顺序进入 S，P 为空、R 为 `void`。
- **展开与收起。** 点击按钮执行 `state.expanded = !state.expanded`。导出的 `toggleDetails()` 仍对当前实例原有的 `expanded` 取反再写回。写入不是常量，也不应把旧值变成参数。
- **切换页签。** 双页签只有 `"list" | "settings"` 两种取值。模板的「设置」按钮执行已有的 `switchTab("settings")`，该函数先写当前页，再清空筛选词。导出的 `openSettings()` 仍调用原函数，参数是模板给的字面量；当前已经在设置页时也执行两次写入。不把源码中的页签类型放宽成 `string`。
- **编辑框快捷提交。** 从真实键盘回调收到三个字段开始。普通 Enter 先对当次事件同步调用 `preventDefault()`，再用 `void submit()` 启动本地异步函数；后者立即发起一次独立的提交请求，等待该请求结束。Shift+Enter、正在组字和其他键不做任何动作。外层 `onEditorKey()` 不等待请求，也不返回它的 Promise。取消端口和提交端口分别绑定真实动作，不把本地函数冒充外部端口。


## TS 事件的赋值、绑定与 Promise 对照

**在已取得回执向量上计数。** `count from rows as row yield row.amount` 对投影值计数，不省略读取 `rows` 的实际外部调用。`count distinct` 只去重投影出来的 `amount`；例如两条金额均为 `0.5` 的记录，前者数出 2，后者数出 1。金额值不需要整数证据，计数结果本身仍是整数。两者都保留明确的来源、投影和去重差异。


- **有条件地写提示。** 已有非空类型文本状态执行 `state.notice ||= "fallback"`，只在空字符串时产生写入；把字段声明改为 `string | null` 并使用 `state.notice ??= "fallback"`，只在 null 路径写入，空字符串不得被替换。没有写入的路径不生成「写回原值」。
- **隔离页签状态与本地调用。** 组合例仍保留原样。另用相同有限联合域的 `tab` 和 `saved` 做直写 `state.tab = state.saved`，不引入 helper 或右侧字符串字面量。单独比较本地函数执行 `state.expanded = true` 和入口直接写 true：同一个状态槽、同一次真实写入、无额外的宿主调用。两种输入各自断言完整 PERS。
- **同一个 Promise 不重复取得。** `pending = counter.read()` 发一次请求；两次 `await pending` 都来自该次回执。分别把值写入 first 和 second 时，两笔写入引用同一绑定，不能再调用一次。
- **并行发起与等待顺序。** 先发起 left 请求，再发起 right 请求，然后先等 right 并写 right，最后等 left 并写 left。S 中两次发起在两次写入之前；写 right 读第二次回执，写 left 读第一次。两个端口在本例只有正常完成合同，不建造未知拒绝分支。
- **跨等待的旧值。** 在 await 前捕获 `state.current`，取得回执后写 current，再把捕获值写 before、把读回的 current 写 after。S 里的 before 仍引用入口旧值，after 引用回执。例中外部请求不改该组件的 VO。

**异步回执里的精确数**　符合[业务数值的精确合同](../../../../design/chapters/06-业务至上.md#bf-02-业务数值的精确合同)的 `Promise<number>` 回执可以是小数。用它加 `0.5` 写入状态时，只在调用成功的域内能使用回执；拒绝路径保留原先的写入及异常。多次等待同一任务不会再次调用外部服务，两次写入加上各自的小数偏移，仍引用同一个回执。若回执是带 `amount: number` 的记录，`amount + amount === 3` 也不能判成恒假。

同一成功回执上的固定偏移可以合并，例如 `(amount + 0.125) + 0.375` 化成 `amount + 0.5`。这只合并常量，不能把回执读到它的成功域之外，也不能合并两次独立调用所取得的数值。

**回执向量内按投影计数，不能把 NULL 当一行。** 除整数，`count … yield` 也能对已取得行的文字或布尔字段计数。声明 `memo: string | null` 的记录保留 `memo: text?`，不补空串，也不丢掉这次回执取得；普通 count 跳过 null，distinct 再去重。例如 `[null, "A", "A"]` 对应普通计数 2、去重后 1。本地类型别名或 `null | string` 不改变已查证的字段合同。

**可空回执字段直接交付，不由前端代替求值。** 若已等待的回执字段是 `memo: string | null`，原样赋给可空状态就保持该值；原生 `memo ?? fallback` 和等价的严格 null 分支只在 null 时求 fallback，不把空串当 null。归一化保留同一次外部调用和它所取得的字段。一次按源码求值，不引入会覆盖入口参数的临时绑定。

标明为 `string | null` 的标量也按取得来源分别交付：处理器的必填可空形参仍在 P；端口的可空回执仅绑定到实际调用；把可空形参原样传给接受它的端口时，不在调用前补默认值。类型别名和联合类型成员的书写次序不改变这个合同。

**首项的缺省取决于有没有选中行。** 对实际回执的已取得记录向量排序，再选 `memo: string | null`：空行集用缺省，首项为 null 则保留 null，首项为空字符串也原样保留。有筛选时先看筛选后的行集；声明为非空文本才可将取得的首项与缺省直接合并为 COALESCE。可空性来自产生该向量的端口声明，不从关系别名或别的回执猜测。只改行别名不能改变完整 PERS；生成的行槽也不能遮住同名的真实入口参数。

用原生严格比较判断这次首项是否为 null：非空缺省不能命中 null，只有命中的行本身为 null 才能命中。若行与缺省都证明非空，比较恒为 false；取得该向量的外部调用仍发生。

文本比较按源码从左到右取值。左操作数抛出时，不执行右操作数或最终状态写入；左侧正常完成的路径仍记录右侧实际取得的环境值，即使比较本身化成常量。

若文本已取得且确定为非空值，原生 `??` 不执行带观察的后备函数，空字符串同样不是 null。只有确定为 null 才执行后备函数；它读取的环境值不因最后只返回文本常量而消失。

**TypeScript 也可交付已定义的精确局部运算。** 用 `@normalizer-ir` 对 `1.125` 做两位 `HALF_EVEN` 舍入，结果是 `1.12`（第二位 2 为偶数）。随后只发生一次对 `state.total` 的写入，不构造任何外部调用或回执；入口正常返回 void。

**没有返回值不是字段的类型。** 外部端口可以整体正常完成而无回执值（如 `Promise<void>`）；若合同声明返回一个记录，记录成员就必须有业务值类型。`{ detail: void }` 应报告合同错误而不生成 PERS，即使入口不读取 detail 也不能把无值伪装成一个成员。

**复用同一命名记录，不重复展开类型。** 回执的两条字段若引用同一已声明记录，两条字段都指向那个原有类型。嵌套多层时，把每个命名类型和各自的字段关系交付一次即可，不为每条到达路径造同名副本。该入口仍保留一次外部取得和一次后续状态写入；一旦资源不足，要报告分析未完成，不能把合法输入报成内核故障或产出截断类型。

**嵌套投影依声明逐层核对。** 若 `Line.measure` 已声明为 `Measure`，且后者只有 `amount`，投影 `row.measure.missing` 不成立。应指出原入口或原指令位置，拒绝生成 PERS，不能把缺列当成 0，也不能只报内部适配文件的位置。

**记录数组只计数时仍保留嵌套类型。** 外部端口返回 `Item[]`，其中 `Item.child` 是带 `id` 的 `Child`。入口只统计数组有多少项并写入已有状态，不读取 `child`：空数组写 0，两项写 2；保留一次端口调用、其回执中的两层类型和一次状态写入，不把嵌套字段当成额外行。

**依次处理三次有失败合同的调用。** 前一次调用失败后才发下一次：第一次成功就写其布尔回执；第一次失败、第二次成功就写第二次回执；前两次都失败才发第三次，第三次成功写回执、失败写 true。每次调用的回执只在调用实际发生后可用，写入和调用按原顺序保留，三个异常都由对应 catch 处理。
