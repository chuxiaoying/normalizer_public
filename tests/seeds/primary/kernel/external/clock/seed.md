# 环境时间的读取

**测试意图分类**　内核-环境观察与外部调用-环境时间的读取

读取执行到此处的时间，再减去入口给定的起点，两者各有自己的来源。

## 原程序

```java
class ClockRead {
    static long run(long start) {
        return System.currentTimeMillis() - start;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/external-boundaries/external-clock-read.md)。本主例选取的正式入口是 `src/ClockRead.java#ClockRead.run`。

[ClockRead.java](original/src/ClockRead.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/ClockRead.java#ClockRead.run
  returns: number
P:
  parameters:
    start:
      position: 0
      type: number
E:
  $a_0:
    kind: acquisition
    operation: normalizer.intrinsics.N.currentTimeMillis
    type: number
R: $a_0 - start
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
