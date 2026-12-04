# 表达式基本演算

**测试意图分类**　内核-基础-表达式基本演算

value 未知时执行整数加一，入口仍只有一个参数，返回式应为 value + 1。

## 输入原始代码

```java
class HelloWorld {
    static int addOne(int value) {
        return value + 1;
    }
}
```

## 分析副本

原样交付。

## 预期 PERS

```yaml
schema: normalizer.pers/1

entry:
  function: src/HelloWorld.java#HelloWorld.addOne
  returns: number

P:
  parameters:
    value:
      position: 0
      type: number

R: value + 1
```

[正式主用例](../../../e2e/cases/topics/expression-simplification/java-static/HelloWorld.addOne/original/case.yaml) · [扩散规则](../../seed-tree.yaml)
