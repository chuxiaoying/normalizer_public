# 成员名称与所属类型

**测试意图分类**　语言-Java-成员名称与所属类型

两个类可以各有同名方法，带类名的调用只执行实际指定类型里的实现。

## 原程序

```java
class Catalog {
    static int price() { return Price.price(); }
}
class Price {
    static int price() { return 12; }
}
class OtherPrice {
    static int price() { return 99; }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/basic-contracts/java-source-name-closure.md)。本主例选取的正式入口是 `src/Catalog.java#Catalog.price`。

[Catalog.java](original/src/Catalog.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/Catalog.java#Catalog.price
  returns: number
P:
  parameters: {}
R: "12"
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
