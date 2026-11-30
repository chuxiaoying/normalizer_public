# Java：普通标量 CASE 什么时候要提取 LET

## 设计意图

先化简整个业务值，再决定是否给仍然重复的子式命名。普通标量和含 CASE 的聚合用同一原则：两处引用必须在同一取得域，且绑定后严格减少结构。源码局部名和分支写法不决定输出。

## 输入原始代码

```java
class CaseParity {
    static int evaluate(boolean enabled, int a, int b, int shift, boolean include) {
        int selected = enabled ? a : b;
        return (selected + shift) * (selected - shift);
    }
}
```

## AI 预处理结果

**原样通过。** 条件表达式及精确整数运算都是 Java 原生写法。不能让预处理替内核分配 LET，也不需要把原程序改成 CASE。

## 归一化最终结果

`selected` 的两个引用都已取得。单独把任一加减法移进 CASE 只会复制运算，不减少条件臂；乘法的直接操作数并不是相同的 CASE。不做无收益的展开，保留重复子式，提取一次就少写一份完整 CASE。减法的操作数次序不变。

```yaml
schema: normalizer.pers/1
entry: { function: src/CaseParity.java#CaseParity.evaluate, returns: number }
P:
  parameters:
    enabled: { position: 0, type: bool }
    a: { position: 1, type: number }
    b: { position: 2, type: number }
    shift: { position: 3, type: number }
    include: { position: 4, type: bool }
R: |-
  LET $l_0 = CASE WHEN enabled THEN a ELSE b END
  IN (shift + $l_0) * ($l_0 - shift)
```

| 对照 | 必须保留的区别 |
| --- | --- |
| 反写条件并同时交换两臂，改局部名 | PERS 与原例完全一致。 |
| 只返回 `selected - shift` | 只使用一次，保持内联。 |
| 直接返回 `selected * selected` | 两个相同的完整 CASE 可同步取臂；先化为 `CASE WHEN enabled THEN a * a ELSE b * b END`，没有需要提取的重复。 |
| 原表达式再加 `include ? selected + shift : 0` | 第三个引用仍在外层条件域内内联；前两个同域引用仍共享一个 LET，不把这第三处纳入共同绑定。 |

**嵌套候选对照**　令 `D = ((selected + shift) * a) - b`，返回由 `D, D, selected` 组成的单个值。在同一安全域里，提取 `selected` 后，D 只引用该绑定，本身不再含 CASE；完整结果只提取 `selected`，不能让 D 因为在内联基准中曾出现两次就再成一条无 CASE 的 LET。

**同域、不同值也能逐臂化简。** 两个完整 CASE 都由同一个已取得的 `enabled` 分隔，左、右分别取 7／23 与 2／8 时，相减按左减右，在两臂化成 5／15；不要求左、右 CASE 的值相同。把第二个 CASE 的守卫取反并交换两臂后，仍可逐臂相乘，例如 3／5 乘 4／7 得 12／35。两份 CASE 若分别取决于 `enabled` 和 `include`，就没有同一分隔，保留两份选择，不展开四个组合。仅适用于已取得的精确整数与纯总运算，不扩大任何值的取得域。

**把共同整数结果乘以精确小数。** 在原例两个取得域相同的整数引用外乘一个 `double adjustment`，仍然只为重复的整数 CASE 提取一个 LET。乘数保留为精确业务 number，不移动减法的左右项，也不复制 CASE。例：`a=7, b=4, shift=2, adjustment=0.25` 时，两个分支分别得到 11.25 和 3。
