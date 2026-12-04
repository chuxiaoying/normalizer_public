# 堆变量归约

**测试意图分类**　内核-基础-堆变量归约

对象即使引用自身，读取一个确定字段也只沿实际访问路径求值。

## 原程序

```java
class Node { Node next; int value; }
class CycleState {
    Node root;
    int read() { return root.next.value; }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/state-and-aliasing/java-cycle-observable.md)。本主例选取的正式入口是 `src/CycleState.java#Beans.ENTRY.read`。

[CycleState.java](original/src/CycleState.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
types:
  Node:
    fields:
      next: Node
      value: number
entry:
  function: src/CycleState.java#Beans.ENTRY.read
  returns: number
P:
  parameters: {}
E:
  root:
    kind: state
    source: src/CycleState.java#Beans.ENTRY.root
    fields:
      next: Node
      value: number
R: root.next.value
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
