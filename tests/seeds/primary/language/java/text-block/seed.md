# 文本块字面量

**测试意图分类**　语言-Java-文本块字面量

Java 文本块先处理附带缩进，再解释转义，最终返回的字符包括有意保留的空格与续行结果。

## 原程序

```java
class TextBlock {
    static String read() {
        return """
            first\s
              second\
            third
            """;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/basic-contracts/java-text-block-literal.md)。本主例选取的正式入口是 `src/TextBlock.java#TextBlock.read`。

[TextBlock.java](original/src/TextBlock.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/TextBlock.java#TextBlock.read
  returns: text
P:
  parameters: {}
R: '"first \n  secondthird\n"'
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
