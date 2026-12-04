# 短路求值

**测试意图分类**　内核-基础-短路求值

左边的开关为真才调用右边的端口，返回值也只能在那条路径引用该次回执。

## 原程序

```java
import normalizer.intrinsics.N;

class GuardWithProbe {
    static final GuardWithProbe INSTANCE = new GuardWithProbe(new Probe());

    @N.External
    private final Probe probe;

    GuardWithProbe(Probe probe) { this.probe = probe; }

    boolean allowed(boolean active, int value) {
        return active && probe.read(value) > 0;
    }
}

class Probe { native int read(int value); }
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/control-flow/java-short-circuit.md)。本主例选取的正式入口是 `src/GuardWithProbe.java#GuardWithProbe.INSTANCE.allowed`。

[GuardWithProbe.java](original/src/GuardWithProbe.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/GuardWithProbe.java#GuardWithProbe.INSTANCE.allowed
  returns: bool
P:
  parameters:
    active:
      position: 0
      type: bool
    value:
      position: 1
      type: number
S:
  - call:
      external: src/GuardWithProbe.java#GuardWithProbe.INSTANCE.probe.read
      args:
        - value
      returns: number
      result: $e_0
      when: active
R: CASE WHEN active THEN $e_0 > 0 ELSE false END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
