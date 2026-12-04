# SQL 空值

**测试意图分类**　内核-关系数据读写-SQL 空值

选中一行且其备注为空，与根本没有选中行，是两个不同的问题。

## 原程序

```java
import normalizer.intrinsics.N;
class BillMemoRow {
    int id;
    @N.Nullable String memo;
}
class NullMemoService {
    static boolean firstRowHasNullMemo(int accountId) {
        BillMemoRow[] bills;
        /* @normalizer-ir
           bills = from bill as b
               where b.account_id == accountId
               yield { id: b.id, memo: b.memo }
        */
        @N.Nullable BillMemoRow match;
        /* @normalizer-ir
           match = first from bills as row
               order by row.id
               yield row else null
        */
        if (match != null) return match.memo == null;
        return false;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/relational-data/java-null-semantics.md)。本主例选取的正式入口是 `src/NullMemoService.java#NullMemoService.firstRowHasNullMemo`。

[NullMemoService.java](original/src/NullMemoService.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/NullMemoService.java#NullMemoService.firstRowHasNullMemo
  returns: bool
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
      memo: text?
R: |-
  CASE
    WHEN 0 < COALESCE(SUM(SELECT 1 FROM bill WHERE bill.account_id == accountId), 0) THEN null == FIRST(bill.memo FROM bill WHERE bill.account_id == accountId ORDER BY bill.id)
    ELSE false
  END
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
