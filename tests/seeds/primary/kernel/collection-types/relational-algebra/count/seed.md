# count · 数出命中项

**测试意图分类**　内核-集合类型-关系代数-count · 数出命中项

只统计指定账户中金额为正的账单。每条命中记录贡献一，重复金额仍分别计数。

## 原程序

```java
import java.util.List;
import org.apache.ibatis.annotations.Select;

class PositiveCount {
    private final BillMapper billMapper;

    PositiveCount(BillMapper billMapper) {
        this.billMapper = billMapper;
    }

    int count(int accountId) {
        int count = 0;
        for (BillRow row : billMapper.selectRows(accountId)) {
            if (row.amount > 0) {
                count++;
            }
        }
        return count;
    }
}

interface BillMapper {
    @Select("""
        SELECT amount
        FROM bill
        WHERE account_id = #{accountId}
    """)
    List<BillRow> selectRows(int accountId);
}

class BillRow {
    int amount;
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../../topics/collections/java-filter.md)。本主例选取的正式入口是 `src/PositiveCount.java#PositiveCount.count`。

[PositiveCount.java](original/src/PositiveCount.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/PositiveCount.java#PositiveCount.count
  returns: number
P:
  parameters:
    accountId:
      position: 0
      type: number
E:
  bill:
    columns:
      account_id: number
      amount: number
    kind: table
    source: bill
R: |-
  COALESCE(
    SUM(
      SELECT 1
      FROM bill
      WHERE bill.account_id == accountId
        AND bill.amount > 0
    ),
    0
  )
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../../seed-tree.yaml)
