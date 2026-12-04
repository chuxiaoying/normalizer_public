# 有序查询结果按位置读取

**测试意图分类**　内核-关系数据读写-有序查询结果按位置读取

先按查询顺序取得备注数组，再读第二项；读到空备注与数组太短导致越界有不同结果。

## 原程序

```java
import java.util.List;

class MemoSlot {
    int id;
    int priority;
    String memo;
}

interface BillMapper {
    // SELECT id, priority, memo FROM bill WHERE account_id = :accountId
    // ORDER BY priority, id. bill.id is a non-null unique primary key.
    // The result is materialized in that order; memo may be SQL NULL.
    List<MemoSlot> read(int accountId);
}

class OrderedMemo {
    private final BillMapper bills;

    OrderedMemo(BillMapper bills) {
        this.bills = bills;
    }

    String atOffset(int accountId) {
        MemoSlot[] rows = bills.read(accountId).toArray(new MemoSlot[0]);
        return rows[1].memo;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../compositions/relational-data-and-collections/composition-relation-to-array.md)。本主例选取的正式入口是 `src/OrderedMemo.java#OrderedMemo.atOffset`。

[OrderedMemo.java](original/src/OrderedMemo.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/OrderedMemo.java#OrderedMemo.atOffset
  returns: text?
P:
  parameters:
    accountId:
      position: 0
      type: number
E:
  bill:
    kind: table
    source: bill
    columns:
      account_id: number
      id: number
      priority: number
      memo: text?
R: (SELECT bill.memo FROM bill WHERE bill.account_id == accountId ORDER BY bill.priority, bill.id)[1]
throws:
  - type: java.lang.ArrayIndexOutOfBoundsException
    when: |-
      2 > COALESCE(
        SUM(
          SELECT 1
          FROM bill
          WHERE bill.account_id == accountId
        ),
        0
      )
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
