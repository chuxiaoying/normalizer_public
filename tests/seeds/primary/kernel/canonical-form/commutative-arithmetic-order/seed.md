# 加乘排列与结合

**测试意图分类**　内核-统一定形-加乘排列与结合

两个已经取得的数值相加，交换写法仍应交付同一个加法表达式。

## 输入原始代码

```java
class Order {
    static int total(int base, int value) {
        return value + base;
    }
}
```

## 预处理结果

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

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
