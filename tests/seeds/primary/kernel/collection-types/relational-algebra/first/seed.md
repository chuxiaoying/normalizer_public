# first · 有序首项

**测试意图分类**　内核-集合类型-关系代数-first · 有序首项

沿账单已有的顺序，取第一条符合条件的金额；直到最后也没有命中才取缺省值。

## 原程序

```java
import java.util.List;
import org.apache.ibatis.annotations.Select;

class ArrearsService {
    private final BillMapper billMapper;

    ArrearsService(BillMapper billMapper) {
        this.billMapper = billMapper;
    }

    int firstPayableAmount(int accountId, int today) {
        for (BillRow row : billMapper.selectOpenBills(accountId)) {
            if (row.dueDate > today) {
                continue;
            }
            if (row.amount > 0) {
                return row.amount;
            }
        }
        return 0;
    }
}

interface BillMapper {
    @Select("""
        SELECT id,
               account_id AS accountId,
               due_date AS dueDate,
               amount,
               priority
        FROM bill
        WHERE account_id = #{accountId}
          AND status = 'OPEN'
        ORDER BY priority, due_date, id
    """)
    List<BillRow> selectOpenBills(int accountId);
}

class BillRow {
    int id;
    int accountId;
    int dueDate;
    int amount;
    int priority;
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../../topics/loops-and-termination/java-loop-early-exit.md)。本主例选取的正式入口是 `src/ArrearsService.java#ArrearsService.INSTANCE.firstPayableAmount`。

[ArrearsService.java](original/src/ArrearsService.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/ArrearsService.java#ArrearsService.INSTANCE.firstPayableAmount
  returns: number
P:
  parameters:
    accountId:
      position: 0
      type: number
    today:
      position: 1
      type: number
E:
  bill:
    kind: table
    source: bill
    columns:
      id: number
      account_id: number
      due_date: number
      amount: number
      priority: number
      status: text
R: |-
  COALESCE(
    FIRST(bill.amount
      FROM bill
      WHERE bill.account_id == accountId
        AND bill.status == "OPEN"
        AND bill.amount > 0
        AND bill.due_date <= today
      ORDER BY bill.priority, bill.due_date, bill.id
    ),
    0
  )
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../../seed-tree.yaml)
