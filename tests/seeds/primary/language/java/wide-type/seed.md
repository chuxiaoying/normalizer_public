# 宽类型的运行时判断

**测试意图分类**　语言-Java-宽类型的运行时判断

Object 入参实际是文本才按文本返回，其他值沿源码指定的异常路径完成。

## 原程序

```java
class Entry {
    static String read(Object value) {
        if (value instanceof String text) return text;
        throw new IllegalArgumentException("Expected text");
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/language-entries/java-wide-text-pattern.md)。本主例选取的正式入口是 `src/Entry.java#Entry.read`。

[Entry.java](original/src/Entry.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/Entry.java#Entry.read
  returns: text
P:
  parameters:
    value:
      position: 0
      type: unknown
R: value
throws:
  - type: java.lang.IllegalArgumentException
    when: '"string" != typeof(value)'
    payload: '"Expected text"'
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
