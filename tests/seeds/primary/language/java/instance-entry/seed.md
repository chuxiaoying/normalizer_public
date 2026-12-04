# 实例方法入口

**测试意图分类**　语言-Java-实例方法入口

由已装配的实例确定要执行的方法；无状态接收者上的求和只需要两个业务参数。

## 原程序

```java
class InstanceEntry {
    int add(int value, int fee) {
        return value + fee;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/language-entries/java-instance-entry.md)。本主例选取的正式入口是 `src/InstanceEntry.java#InstanceEntry.INSTANCE.add`。

[InstanceEntry.java](original/src/InstanceEntry.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/InstanceEntry.java#InstanceEntry.INSTANCE.add
  returns: number
P:
  parameters:
    value:
      position: 0
      type: number
    fee:
      position: 1
      type: number
R: fee + value
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
