# 同一状态的读写次序

**测试意图分类**　内核-状态-同一状态的读写次序

先读旧值、写入、再读新值。即使返回的差可以化简，中间的真实写入也要保留。

## 原程序

```java
class Ledger {
    int balance;

    int delta(int amount) {
        int before = balance;
        balance = balance + amount;
        return balance - before;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/state-and-aliasing/java-multi-write-read-order.md)。本主例选取的正式入口是 `src/Ledger.java#Beans.ENTRY.delta`。

[Ledger.java](original/src/Ledger.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/Ledger.java#Beans.ENTRY.delta
  returns: number
P:
  parameters:
    amount:
      position: 0
      type: number
E:
  balance:
    kind: state
    source: src/Ledger.java#Beans.ENTRY.balance
    type: number
S:
  - write:
      target: balance
      value: balance + amount
R: amount
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
