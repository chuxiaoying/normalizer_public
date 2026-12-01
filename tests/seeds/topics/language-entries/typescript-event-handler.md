# Hello World：观察一次点击，不把事件登记算进去

## 设计意图

页面初始化只负责创建状态和登记回调。这里归一化的是宿主已经分发的一次点击：接收这次事件给出的两个值，只记录本次回调对现存状态的写入。登记不算作这次调用的外部动作，也不能因此漏掉实际写入。

## 输入原始代码

`src/Click.ts`：

```ts
declare const button: { onClick(callback: (reset: boolean, value: number) => void): void };
const counter = {count: 0};

button.onClick((reset, value) => {
  counter.count = reset ? 0 : value;
});
```

## AI 预处理结果

去掉只在安装阶段运行的登记，把被登记的闭合函数体交成具名导出；状态仍是页面已经持有的状态。这里只改观察入口，不改回调内部的选择和写入。

```diff
--- a/src/Click.ts
+++ b/src/Click.ts
@@ -1,6 +1,6 @@
-declare const button: { onClick(callback: (reset: boolean, value: number) => void): void };
+/** @N entryState */
 const counter = {count: 0};

-button.onClick((reset, value) => {
+export function onClick(reset: boolean, value: number): void {
   counter.count = reset ? 0 : value;
-});
+}
```

## 归一化最终结果

```yaml
schema: normalizer.pers/1
entry: { function: src/Click.ts#onClick, returns: void }
P:
  parameters:
    reset: { position: 0, type: bool }
    value: { position: 1, type: number }
E:
  counter:
    kind: state
    source: src/Click.ts#counter
    fields: { count: number }
S:
  - write: { target: counter.count, value: CASE WHEN reset THEN 0 ELSE value END }
R: void
```

`reset` 为真写 0，否则写这次点击携带的 `value`，两条路径都确实写一次。`counter` 不是形参。若还导出一个看起来相似的 `onHover`，本次并不调用它；若交付输入仍有未被关闭的模块登记或状态标记丢失，应拒绝而不是假设宿主行为。

[第七章的对应原例](../../../../design/chapters/07-PERS登场.md)：第七章的同步事件直接通过模块入口验收：按顺序写两次页面状态，正常返回 void。

**判别例。** 在同步点击回调里，先写状态的实参即使随后抛出原生文本，先前写入仍须保留。其余实参、回调后续写入和正常完成只存在于未抛出的路径；同一实参的值在被调用方法中复用两次，不重写状态或重读时钟。原生文本原样列入异常完成，不替它发明异常类型。

**同步事件里的精确数**　按[业务数值的精确合同](../../../../design/chapters/06-业务至上.md#bf-02-业务数值的精确合同)，入口的 `value: number` 和已声明的数值状态都可能有分数。写入 `value + 0.5` 不截断；`value > 0 && value < 1` 在 `value = 0.5` 时可以选择真臂。若真臂先读时钟再写入状态，只在真臂取得回执，且动作留在那次写入之前。先写 `0.1 + 0.2`，再把同一字段加 `0.1`，S 保留两次按序写入，值分别是 `0.3`、`0.4`。

**数组字段仍来自同一个事件参数。** 同步回调可接收 `ClickEvent = { values: number[] }`，先以 `const values = event.values` 取得数组，再写 `counter.count`。只写常量 `1` 的对照仍须执行字段读取并保留原 P；改为写 `values.length` 时，S 的写入值是 `LENGTH(event.values)`，不新增独立长度入参。两者在 types 中保留数组字段，在 E 中保留原 counter，各发生一次写入并正常返回 void；依据是 SE-01、RA-11 与 PERS-01/02。

**按条件选择已有状态写入。** 点击回调可从两个已声明的状态根中选一个后再写字段。若 `draft.ready` 为真，就增加 `draft.units`；否则只增加 `reserve.units`。最后无条件清除 `draft.ready`。两条互斥写入的守卫读的是清除之前的状态，不能给未选中的字段补一次写回。把选择式拆成两条带守卫的独立写入并保留最后一次清除，结果应与原选择式相同。

**记录型字段保存传入的同一引用。** 对已有状态 `const state = { inner: { units: 0 } }`，回调执行 `state.inner = input` 后，state 根身份不变，inner 字段指向本次传入的 input。按 SE-01、PERS-01/02，S 记录 `target: state.inner`、`value: input`，正常返回 void；不能改成只复制 input.units，也不能当作替换 state 根。输入类型和原状态字段仍分别声明，后续通过 input 修改字段时，别名关系应保留。
