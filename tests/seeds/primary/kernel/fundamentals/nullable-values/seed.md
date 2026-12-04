# 输入与字段的可空性

**测试意图分类**　内核-基础-输入与字段的可空性

普通文本形参按非空合同直接返回，不为它凭空添加一条空值路径。

## 原程序

```java
class Greeting {
    static String label(String name, String fallback) {
        return name;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/basic-contracts/java-nonnull-input.md)。本主例选取的正式入口是 `src/Greeting.java#Greeting.label`。

[Greeting.java](original/src/Greeting.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/Greeting.java#Greeting.label
  returns: text
P:
  parameters:
    name:
      position: 0
      type: text
    fallback:
      position: 1
      type: text
R: name
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
