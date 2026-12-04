# 分组与聚合

**测试意图分类**　内核-关系数据读写-分组与聚合

按账单状态分组，再数组数；多条同状态账单只形成一个组。

## 原程序

```java
class BillGroupRow {
    String status;
    int account_id;
}
class GroupService {
    static int statusGroupCount() {
        BillGroupRow[] bills;
        /* @normalizer-ir
           bills = from bill as row yield { status: row.status, account_id: row.account_id }
        */
        int count;
        /* @normalizer-ir
           count = count groups from bills as b by b.status
        */
        return count;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/relational-data/java-group-aggregate.md)。本主例选取的正式入口是 `src/GroupService.java#GroupService.statusGroupCount`。

[GroupService.java](original/src/GroupService.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/GroupService.java#GroupService.statusGroupCount
  returns: number
P:
  parameters: {}
E:
  bill:
    kind: table
    source: bill
    columns:
      status: text
      account_id: number
R: |-
  COALESCE(
    SUM(
      SELECT 1
      FROM (
        SELECT bill.status
        FROM bill
        GROUP BY bill.status
      ) AS groups
    ),
    0
  )
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
