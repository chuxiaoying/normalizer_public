# 业务编号回卷

**测试意图分类**　内核-业务数值-业务编号回卷

编号只在源码规定的阈值回到起点，其他值照常加一。

## 原程序

```java
class Sequence {
    static int next(int current) {
        if (current == 2147483647) return -2147483648;
        return current + 1;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/number-domain/java-explicit-rollover.md)。本主例选取的正式入口是 `src/Sequence.java#Sequence.next`。

[Sequence.java](original/src/Sequence.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/Sequence.java#Sequence.next
  returns: number
P:
  parameters:
    current:
      position: 0
      type: number
R: |-
  CASE
    WHEN current == 2147483647 THEN -2147483648
    ELSE current + 1
  END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
