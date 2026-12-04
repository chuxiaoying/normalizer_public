# 别名写入与读回

**测试意图分类**　内核-状态-别名写入与读回

从一个引用写入额度，再从另一个引用读取；它们指向同一对象时才能看到刚写的值。

## 原程序

```java
class Quota { int units; }
class Account {
    Quota quota;
    int reset(Quota observer) {
        quota.units = 7;
        return observer.units;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/state-and-aliasing/java-state-alias.md)。本主例选取的正式入口是 `src/Account.java#Beans.ENTRY.reset`。

[Account.java](original/src/Account.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
types:
  Quota:
    fields:
      units: number
entry:
  function: src/Account.java#Beans.ENTRY.reset
  returns: number
P:
  parameters:
    observer:
      position: 0
      type: Quota?
E:
  quota:
    kind: state
    source: src/Account.java#Beans.ENTRY.quota
    fields:
      units: number
S:
  - write:
      target: quota.units
      value: "7"
R: |-
  CASE
    WHEN quota == observer THEN 7
    ELSE observer.units
  END
throws:
  - type: java.lang.NullPointerException
    when: observer == null
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
