# 总布尔项的排列与结合

**测试意图分类**　内核-统一定形-总布尔项的排列与结合

三个布尔入口值都已取得，(balance && address) && consent 定形为 address AND balance AND consent。

## 输入原始代码

```java
class CanonicalChecks {
    static boolean approved(boolean address, boolean balance, boolean consent) {
        return (balance && address) && consent;
    }
}
```

## 分析副本

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalChecks.java#CanonicalChecks.approved, returns: bool }
P:
  parameters:
    address: { position: 0, type: bool }
    balance: { position: 1, type: bool }
    consent: { position: 2, type: bool }
R: address AND balance AND consent
```

[正式主用例](../../../e2e/cases/topics/unified-canonical-form/canonical-total-boolean-order/CanonicalChecks.approved/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
