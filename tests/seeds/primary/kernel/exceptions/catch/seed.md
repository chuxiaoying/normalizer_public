# 抛出与捕获

**测试意图分类**　内核-异常与清理-抛出与捕获

源码抛出的异常若被匹配的处理器接住，入口可以正常返回该处理器给出的值。

## 原程序

```java
class NegativeValue extends RuntimeException {}

class Guarded {
    static int read(int value) {
        try {
            if (value < 0) throw new NegativeValue();
            return value;
        } catch (NegativeValue ignored) {
            return 0;
        }
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/control-flow/java-exception-path.md)。本主例选取的正式入口是 `src/Guarded.java#Guarded.read`。

[Guarded.java](original/src/Guarded.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/Guarded.java#Guarded.read
  returns: number
P:
  parameters:
    value:
      position: 0
      type: number
R: |-
  CASE
    WHEN value > 0 THEN value
    ELSE 0
  END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
