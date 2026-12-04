# 函数inline归约

**测试意图分类**　内核-基础-函数inline归约

穿过三层本地函数后，入口仍是在同一份数值上依次加一、加基数、按上限封顶。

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

## 预处理结果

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

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
