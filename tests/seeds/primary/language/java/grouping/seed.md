# 括号与类型转换

**测试意图分类**　语言-Java-括号与类型转换

括号中的大写名字若绑定到局部数值，后面的加号仍是加法。

## 原程序

```java
class SignedGrouping {
    static long read(long value) {
        long Upper = value;
        return (Upper) + 1;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/basic-contracts/java-grouping-signed-operand.md)。本主例选取的正式入口是 `src/SignedGrouping.java#SignedGrouping.read`。

[SignedGrouping.java](original/src/SignedGrouping.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/SignedGrouping.java#SignedGrouping.read
  returns: number
P:
  parameters:
    value:
      position: 0
      type: number
R: value + 1
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
