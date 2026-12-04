# 工程声明合法性

**测试意图分类**　语言-Java-工程声明合法性

入口可以单独读懂，同一工程里未调用的方法若使用非法声明，整个分析副本仍应在执行前被拒绝。

## 原程序

```java
class TicketCode {
    static int read(int value) { return value; }
    static native int return();
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/basic-contracts/java-invalid-declaration.md)。本主例选取的正式入口是 `src/TicketCode.java#TicketCode.read`。

[TicketCode.java](original/src/TicketCode.java)

## 预期拒绝

```yaml
fragments:
  - "[SOURCE-PARSE-FAILED]"
  - "[JAVA-RESERVED-METHOD-NAME]"
  - TicketCode.return
  - reserved keyword used as a Java method name
kind: PREPROCESS_REQUIRED
location: src/TicketCode.java
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
