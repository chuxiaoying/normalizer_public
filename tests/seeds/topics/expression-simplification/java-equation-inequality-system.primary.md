# 约束与分区化简

**测试意图分类**　内核-数学化简-约束与分区化简

value + 1 必须等于 target，且 target 可以等于 limit。完整条件保留偏移等式和闭上界。

## 输入原始代码

```java
class System {
    static boolean consistent(int value, int target, int limit) {
        return value + 1 == target && target <= limit;
    }
}
```

## 分析副本

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1

entry:
  function: src/System.java#System.consistent
  returns: bool

P:
  parameters:
    value:
      position: 0
      type: number
    target:
      position: 1
      type: number
    limit:
      position: 2
      type: number

R: limit >= target AND target == value + 1
```

[正式主用例](../../../e2e/cases/topics/expression-simplification/expr-equation-inequality-normal-form/System.consistent/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
