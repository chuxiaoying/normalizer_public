# 等式方向

**测试意图分类**　内核-统一定形-等式方向

把等式左右交换，仍应得到同一种规范写法，两个独立入参都要保留。

## 输入原始代码

```java
class Equation {
    static boolean matches(int value, int target) {
        return value + 1 == target;
    }
}
```

## 预处理结果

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

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
