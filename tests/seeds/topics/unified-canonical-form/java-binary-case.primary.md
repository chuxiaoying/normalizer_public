# 完整二分 CASE 的方向

**测试意图分类**　内核-统一定形-完整二分 CASE 的方向

count 非正时取零，正时取原值。等价地用正数守卫表示同一个完整 CASE。

## 输入原始代码

```java
class CanonicalCount {
    static int clamp(int count) {
        if (count <= 0) return 0;
        return count;
    }
}
```

## 分析副本

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/CanonicalCount.java#CanonicalCount.clamp
  returns: number
P:
  parameters:
    count:
      position: 0
      type: number
R: |-
  CASE
    WHEN count > 0 THEN count
    ELSE 0
  END
```

[正式主用例](../../../e2e/cases/topics/unified-canonical-form/canonical-binary-case/CanonicalCount.clamp/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
