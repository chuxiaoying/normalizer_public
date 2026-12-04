# 赋值的类型检查

**测试意图分类**　语言-Java-赋值的类型检查

复合加法可把计算结果写回较窄的整数左值；先按 Java 判断赋值是否合法，再表达业务数值。

## 原程序

```java
class AssignmentConversion {
    static int read() {
        int value = 99;
        value += 99L;
        return value;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/basic-contracts/java-assignment-conversion.md)。本主例选取的正式入口是 `src/AssignmentConversion.java#AssignmentConversion.read`。

[AssignmentConversion.java](original/src/AssignmentConversion.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/AssignmentConversion.java#AssignmentConversion.read
  returns: number
P:
  parameters: {}
R: "198"
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
