# 等式方向

**测试意图分类**　内核-统一定形-等式方向

将 value + 1 == target 规范为 target == value + 1，入口的两个独立参数都保留。

## 输入原始代码

```java
class Equation {
    static boolean matches(int value, int target) {
        return value + 1 == target;
    }
}
```

## 分析副本

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1

entry:
  function: src/Equation.java#Equation.matches
  returns: bool

P:
  parameters:
    value:
      position: 0
      type: number
    target:
      position: 1
      type: number

R: target == value + 1
```

[正式主用例](../../../e2e/cases/topics/expression-simplification/expr-equation-normal-form/Equation.matches/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
