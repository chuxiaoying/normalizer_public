# 精确小数与舍入

**测试意图分类**　内核-业务数值-精确小数与舍入

按明确的两位精度和中点规则给金额舍入；参数未知时仍保留这项运算。

## 原程序

```java
import java.math.BigDecimal;
import java.math.RoundingMode;

class DecimalPrice {
    static BigDecimal roundPrice(BigDecimal value) {
        return value.setScale(2, RoundingMode.HALF_UP);
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/number-domain/java-decimal-rounding.md)。本主例选取的正式入口是 `src/DecimalPrice.java#DecimalPrice.roundPrice`。

[DecimalPrice.java](original/src/DecimalPrice.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/DecimalPrice.java#DecimalPrice.roundPrice
  returns: number
P:
  parameters:
    value:
      position: 0
      type: number
R: N.round(value, 2, N.HALF_UP)
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
