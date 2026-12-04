# 接口调用的实际接收者

**测试意图分类**　语言-Java-接口调用的实际接收者

只知道参数实现某接口，无法确定这次收到哪个实例；不能任选工程里一个实现来计算。

## 原程序

```java
interface Fee { int apply(int value); }
class FixedFee implements Fee { public int apply(int value) { return value - 1; } }
class RateFee implements Fee { public int apply(int value) { return value / 2; } }
class ScaledFee implements Fee { public int apply(int value) { return value * 2; } }
class Billing {
    static int charge(Fee fee, int value) { return fee.apply(value); }

    static int chargeClosed(boolean fixed, int value) {
        Fee fee = fixed ? new FixedFee() : new ScaledFee();
        return fee.apply(value);
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/objects-and-types/java-polymorphic-dispatch.md)。本主例选取的正式入口是 `src/Billing.java#Billing.charge`。

[Billing.java](original/src/Billing.java)

## 预期拒绝

```yaml
fragments:
  - "[NORM-OUT-OF-SOURCE]"
  - kind=ABORT
  - Billing.charge
  - Fee.apply
  - unsupported
kind: ABORT
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
