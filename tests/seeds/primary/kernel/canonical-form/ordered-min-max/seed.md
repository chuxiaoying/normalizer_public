# 全序取小取大

**测试意图分类**　内核-统一定形-全序取小取大

从两个已取得的数中取较小者，等号分到哪一侧都应得到同一种写法。

## 输入原始代码

```java
class CanonicalQuota {
    static int smaller(int quota, int total) {
        if (total <= quota) return total;
        return quota;
    }
}
```

## 预处理结果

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

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
