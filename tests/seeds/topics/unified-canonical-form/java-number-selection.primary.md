# 全序取小取大

**测试意图分类**　内核-统一定形-全序取小取大

从 quota 和 total 取较小值，比较相等时取两侧任一原值结果相同；等价比较写法交付同一个严格 CASE。

## 输入原始代码

```java
class CanonicalQuota {
    static int smaller(int quota, int total) {
        if (total <= quota) return total;
        return quota;
    }
}
```

## 分析副本

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry: { function: src/CanonicalQuota.java#CanonicalQuota.smaller, returns: number }
P:
  parameters:
    quota: { position: 0, type: number }
    total: { position: 1, type: number }
R: |-
  CASE
    WHEN quota > total THEN total
    ELSE quota
  END
```

[正式主用例](../../../e2e/cases/topics/unified-canonical-form/canonical-number-selection/CanonicalQuota.smaller/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
