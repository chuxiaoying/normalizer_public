# 总布尔项的排列与结合

**测试意图分类**　内核-统一定形-总布尔项的排列与结合

三个已经取得的布尔值做合取，改变括号和排列仍得到同一条布尔式。

## 输入原始代码

```java
class CanonicalChecks {
    static boolean approved(boolean address, boolean balance, boolean consent) {
        return (balance && address) && consent;
    }
}
```

## 预处理结果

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

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
