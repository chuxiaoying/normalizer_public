# Hello World：布尔代数消去无效开关

## 设计意图

对照完全互补的分支与仅看起来相反的两个输入。总谓词的冗余开关可消去；改阈值或把反面换成不同输入后应留下新条件。

## 输入原始代码

入口接收一个分数和一个偏好开关。业务条件要求分数达到 60，偏好开关只出现在两个互补分支中。

```java
class Eligibility {
    static boolean eligible(int score, boolean preferred) {
        boolean active = score >= 60;
        return (active && preferred) || (active && !preferred);
    }
}
```

## AI 预处理结果

**原样通过。** 代码只使用 Java 原生布尔运算和比较，没有外部库、循环或语言扩展。Normalizer 直接接收这段 Java。

**预处理要点**：布尔恒等式属于内核表达式化简职责，AI 不预先替内核计算业务答案。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/Eligibility.java#Eligibility.eligible
  returns: bool

P:
  parameters:
    score:
      position: 0
      type: number
    preferred:
      position: 1
      type: bool

R: score > 59
```

`(active && preferred) || (active && !preferred)` 中，`preferred || !preferred` 恒为真，结果只保留 `active`。`preferred` 仍然是完整入口参数，因此保留在 P 中。

另一个验收对照：`(score == 1 || score == 2) && preferred && score != 3` 可以去掉 `score != 3`，因为两个可行值都不是 3，`preferred` 则必须保留。若排除的是 2，就必须失去值 2 的分支，简化成 `preferred AND score == 1`；不能删除这个排除条件后返回原并集。

两端已取得具体整数时，先实际执行比较。`3 <= 3` 和 `-4 < -3` 为真；把前者改成 `3 < 3` 就为假，把等式的右端从 3 改为 4 也为假。这个验收保持入口签名，不能因结果已确定就删掉未用到的参数。

**PERS 验收要点**

- 布尔化简应消除对结果没有影响的输入依赖，同时保留完整入口签名。
- expected 应表达真正决定业务结果的最小条件，不能把源码中的冗余控制流原样带入 PERS。

**从完整真假分支认出运算。** 四个输入各有两种取值，共有 16 种组合。若每条路径的结果只取决于真值的个数是奇是偶，连接四个输入只需三次布尔比较。若前两人至少一人同意、后两人也至少一人同意，则只需三个运算 `(p OR q) AND (g OR r)`。把其中一条路径的结果翻转后，必须重新按这 16 个结果求解。[奇偶](../../../e2e/cases/topics/expression-simplification/expr-boolean-algebra/Eligibility.eligible/boolean-case-parity-4/case.yaml) · [分组审批](../../../e2e/cases/topics/expression-simplification/expr-boolean-algebra/Eligibility.eligible/boolean-case-approvals-4/case.yaml)

三个投票人中，两票就通过。如果第二票本身是两人的合取，第三票是三人的析取，那么每重复引用一票，都要计入它内部的运算。按所有输入检查真值，再按展开后的实际运算数选式。[复合投票](../../../e2e/cases/topics/expression-simplification/expr-boolean-algebra/Eligibility.eligible/boolean-case-two-of-three-groups/case.yaml)

两套互不共享输入的规则相遇时，也能分别化简。例如八个开关分属两组，各组都有自己的四位判定表，只有两组同时通过才放行。这时把两份组内判断各写一次即可。[两张独立判定表](../../../e2e/cases/topics/expression-simplification/expr-boolean-algebra/Eligibility.eligible/boolean-case-independent-truth-tables/case.yaml)
