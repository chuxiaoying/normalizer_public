# 闭合 Lambda

**测试意图分类**　语言-Java-闭合 Lambda

创建函数时捕获本地偏移，调用时才执行函数体；捕获值与本次实参各自参与结果。

## 原程序

```java
interface Calculation {
    int apply(int value);
}

class Quote {
    static int run(int input, int delta) {
        int offset = delta + 1;
        Calculation addOffset = value -> value + offset;
        return addOffset.apply(input);
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/objects-and-types/java-closed-lambda.md)。本主例选取的正式入口是 `src/Quote.java#Quote.run`。

[Quote.java](original/src/Quote.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/Quote.java#Quote.run
  returns: number
P:
  parameters:
    input:
      position: 0
      type: number
    delta:
      position: 1
      type: number
R: delta + input + 1
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
