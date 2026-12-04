# 表达式基本演算

**测试意图分类**　内核-基础-表达式基本演算

一个未知整数加一，结果仍能写成这个入参加一。

## 输入原始代码

```java
class HelloWorld {
    static int addOne(int value) {
        return value + 1;
    }
}
```

## 预处理结果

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

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
