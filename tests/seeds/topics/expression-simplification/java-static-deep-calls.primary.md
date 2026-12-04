# 函数inline归约

**测试意图分类**　内核-基础-函数inline归约

沿三次纯函数调用依次加一、加 base、按 limit 封顶；最终比较使用加完的值。

## 输入原始代码

```java
class Pricing {
    static int normalize(int value) {
        return value + 1;
    }

    static int addBase(int value, int base) {
        return value + base;
    }

    static int cap(int value, int limit) {
        return value > limit ? limit : value;
    }

    static int calculate(int value, int base, int limit) {
        int normalized = normalize(value);
        int withBase = addBase(normalized, base);
        return cap(withBase, limit);
    }
}
```

## 分析副本

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1

entry:
  function: src/Pricing.java#Pricing.calculate
  returns: number

P:
  parameters:
    value:
      position: 0
      type: number
    base:
      position: 1
      type: number
    limit:
      position: 2
      type: number

R: |-
  CASE
    WHEN limit > base + value + 1 THEN base + value + 1
    ELSE limit
  END
```

[正式主用例](../../../e2e/cases/topics/expression-simplification/java-static-deep-calls/Pricing.calculate/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
