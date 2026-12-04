# 加乘排列与结合

**测试意图分类**　内核-统一定形-加乘排列与结合

value + base 与 base + value 对已取得的精确数值等价，两个参数的位置保留，返回式统一为 base + value。

## 输入原始代码

```java
class Order {
    static int total(int base, int value) {
        return value + base;
    }
}
```

## 分析副本

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1

entry:
  function: src/Order.java#Order.total
  returns: number

P:
  parameters:
    base:
      position: 0
      type: number
    value:
      position: 1
      type: number

R: base + value
```

[正式主用例](../../../e2e/cases/topics/unified-canonical-form/expr-associative-commutative-normal-form/Order.total/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
