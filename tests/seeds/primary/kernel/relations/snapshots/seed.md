# 写入前后的查询快照

**测试意图分类**　内核-关系数据读写-写入前后的查询快照

分别在删除前和成功删除后计数，两次观察取自不同快照；删除失败就没有后一次读取。

## 原程序

```java
import java.util.List;

class DbFailure extends RuntimeException {}
class SnapshotRow { int accountId; }

interface BillMapper {
    // SELECT account_id FROM bill WHERE account_id = :accountId.
    // Returns a materialized list on each invocation.
    List<SnapshotRow> selectForAccount(int accountId);

    // Atomic DELETE FROM bill WHERE account_id = :accountId.
    // No trigger/cascade. If it fails, no rows are deleted by this statement.
    int deleteForAccount(int accountId) throws DbFailure;
}

class Snapshot {
    private final BillMapper bills;

    Snapshot(BillMapper bills) {
        this.bills = bills;
    }

    int delta(int accountId) throws DbFailure {
        List<SnapshotRow> oldRows = bills.selectForAccount(accountId);
        int before = oldRows.size();
        bills.deleteForAccount(accountId);
        List<SnapshotRow> newRows = bills.selectForAccount(accountId);
        int after = newRows.size();
        return before - after;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/relational-data/relation-read-after-write-snapshots.md)。本主例选取的正式入口是 `src/Snapshot.java#Snapshot.delta`。

[Snapshot.java](original/src/Snapshot.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/Snapshot.java#Snapshot.delta
  returns: number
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
  $a_0:
    kind: acquisition
    source: bill
    when: completion.is_return($e_0)
    after:
      - result: $e_0
R: |-
  COALESCE(
    SUM(
      SELECT 1
      FROM bill
      WHERE bill.account_id == accountId
    ),
    0
  ) - COALESCE(
    SUM(
      SELECT 1
      FROM $a_0 AS bill
      WHERE bill.account_id == accountId
    ),
    0
  )
S:
  - sql: |-
      DELETE FROM bill
      WHERE bill.account_id = accountId
    result: $e_0
    returns: number
throws:
  - type: DbFailure
    when: completion.is_throw($e_0, DbFailure)
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
