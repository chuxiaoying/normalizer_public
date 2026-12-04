# 循环体的执行与退出

**测试意图分类**　内核-循环-循环体的执行与退出

从零开始逐轮累加索引，每一轮都用上轮留下的和，到上界就结束。

## 原程序

```java
class SmallLoop {
    static int total() {
        int sum = 0;
        for (int i = 0; i < 3; i++) sum += i;
        return sum;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/loops-and-termination/java-constant-bound.md)。本主例选取的正式入口是 `src/SmallLoop.java#SmallLoop.total`。

[SmallLoop.java](original/src/SmallLoop.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/SmallLoop.java#SmallLoop.total
  returns: number
P:
  parameters: {}
R: "3"
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
