# 完整投影后取值

**测试意图分类**　内核-集合类型-完整投影后取值

先给所有行取号，再读首项。即使首项有效，后面的空成员也可能让投影失败。

## 原程序

```java
class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows) {
        int[] ids = new int[rows.length];
        for (int i = 0; i < rows.length; i++) ids[i] = rows[i].ticket.id;
        return ids[0];
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/collections/java-eager-first.md)。本主例选取的正式入口是 `src/Batch.java#Batch.firstId`。

[Batch.java](original/src/Batch.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
types:
  Ticket:
    fields:
      id: number
  Row:
    fields:
      ticket: Ticket?
entry:
  function: src/Batch.java#Batch.firstId
  returns: number
P:
  parameters:
    rows:
      position: 0
      type: Row[]
R: FIRST(r.ticket.id FROM rows AS r)
throws:
  - type: java.lang.ArrayIndexOutOfBoundsException
    when: 0 == LENGTH(rows)
  - type: java.lang.NullPointerException
    when: 0 < COALESCE(SUM(SELECT 1 FROM rows AS r WHERE r.ticket IS NULL), 0)
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
