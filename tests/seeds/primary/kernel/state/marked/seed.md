# 入口已有状态

**测试意图分类**　内核-状态-入口已有状态

被标记的字段从入口已有的快照取值；读它再加一只影响返回值。

## 原程序

```java
import normalizer.intrinsics.N;

class Counter {
    @N.EntryState
    int value;

    int read() {
        return this.value + 1;
    }
}

class Beans {
    static final Counter ENTRY = new Counter();
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/state-and-aliasing/java-explicit-marker.md)。本主例选取的正式入口是 `src/Counter.java#Beans.ENTRY.read`。

[Counter.java](original/src/Counter.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/Counter.java#Beans.ENTRY.read
  returns: number
P:
  parameters: {}
E:
  value:
    kind: state
    source: src/Counter.java#Beans.ENTRY.value
    type: number
R: value + 1
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
