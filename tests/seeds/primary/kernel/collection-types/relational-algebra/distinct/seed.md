# count distinct · 去重计数

**测试意图分类**　内核-集合类型-关系代数-count distinct · 去重计数

两批账单先各取账户，再合并并按账户去重计数；同一账户重复出现只算一次。

## 原程序

```java
import org.apache.ibatis.annotations.Select;
interface BillReport {
    @Select("""
        SELECT COUNT(DISTINCT account_id)
        FROM (
            SELECT bill_id, account_id FROM pending_bill
            UNION ALL
            SELECT bill_id, account_id FROM posted_bill
        ) AS all_bills
        """)
    long countAccounts();
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../../topics/relational-data/sql-projected-distinct.md)。本主例选取的正式入口是 `src/BillReport.java#BillReport.countAccounts`。

[BillReport.java](original/src/BillReport.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/BillReport.java#BillReport.countAccounts
  returns: number
P:
  parameters: {}
E:
  pending_bill:
    kind: table
    source: pending_bill
    columns:
      account_id: number
  posted_bill:
    kind: table
    source: posted_bill
    columns:
      account_id: number
R: |-
  SELECT COUNT(*) FROM (
    SELECT account_id FROM pending_bill
    UNION
    SELECT account_id FROM posted_bill
  ) AS accounts
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../../seed-tree.yaml)
