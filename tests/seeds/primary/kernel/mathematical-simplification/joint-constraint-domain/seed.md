# 约束与分区化简

**测试意图分类**　内核-数学化简-约束与分区化简

一个值既要满足偏移等式，又要落在含端点的上界内。结果须同时保留这两条限制。

## 输入原始代码

```java
class System {
    static boolean consistent(int value, int target, int limit) {
        return value + 1 == target && target <= limit;
    }
}
```

## 预处理结果

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1

entry:
  function: src/System.java#System.consistent
  returns: bool

P:
  parameters:
    value:
      position: 0
      type: number
    target:
      position: 1
      type: number
    limit:
      position: 2
      type: number

R: limit >= target AND target == value + 1
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
