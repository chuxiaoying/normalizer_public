# 完整二分 CASE 的方向

**测试意图分类**　内核-统一定形-完整二分 CASE 的方向

非正数取零、正数取原值。取反条件并交换两臂后，仍应写成同一个 CASE。

## 输入原始代码

```java
class CanonicalCount {
    static int clamp(int count) {
        if (count <= 0) return 0;
        return count;
    }
}
```

## 预处理结果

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

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
