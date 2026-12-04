# 后续取数依赖回执

**测试意图分类**　内核-环境观察与外部调用-后续取数依赖回执

先取得端口给出的额度，再汇总符合条件的账单并封顶；端口失败时后面的账单读取没有发生。

## 原程序

```java
import java.util.List;
import org.apache.ibatis.annotations.Select;

class ProfileFetchError extends RuntimeException {}

class ArrearsService {
    private final ProfileClient profileClient;
    private final BillMapper billMapper;

    ArrearsService(
        ProfileClient profileClient,
        BillMapper billMapper
    ) {
        this.profileClient = profileClient;
        this.billMapper = billMapper;
    }

    int calculatePayable(int accountId, int today)
        throws ProfileFetchError {
        Profile profile = profileClient.fetchProfile(accountId);

        List<BillRow> openBills =
            billMapper.selectOpenBills(accountId);

        int total = openBills.stream()
            .filter(row -> row.dueDate <= today)
            .filter(row -> row.priority >= profile.minPriority)
            .map(row -> row.amount - row.waivedAmount)
            .filter(netAmount -> netAmount > 0)
            .mapToInt(netAmount -> netAmount)
            .sum();

        return total > profile.quota ? profile.quota : total;
    }
}

interface ProfileClient {
    Profile fetchProfile(int accountId) throws ProfileFetchError;
}

interface BillMapper {
    @Select("""
        SELECT account_id AS accountId,
               due_date AS dueDate,
               amount,
               waived_amount AS waivedAmount,
               priority
        FROM bill
        WHERE account_id = #{accountId}
          AND status = 'OPEN'
    """)
    List<BillRow> selectOpenBills(int accountId);
}

class Profile {
    int accountId;
    int minPriority;
    int quota;
}

class BillRow {
    int accountId;
    int dueDate;
    int amount;
    int waivedAmount;
    int priority;
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/relational-data/java-static-external-sql.md)。本主例选取的正式入口是 `src/ArrearsService.java#ArrearsBeans.SERVICE.calculatePayable`。

[ArrearsService.java](original/src/ArrearsService.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
types:
  Profile:
    fields:
      accountId: number
      minPriority: number
      quota: number
entry:
  function: src/ArrearsService.java#ArrearsBeans.SERVICE.calculatePayable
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
      account_id: number
      due_date: number
      amount: number
      waived_amount: number
      priority: number
      status: text
  $a_0:
    kind: acquisition
    source: bill
    when: completion.is_return($e_0)
    after:
      - result: $e_0
S:
  - call:
      external: src/ArrearsService.java#ArrearsBeans.SERVICE.profileClient.fetchProfile
      args:
        - accountId
      returns: Profile
      result: $e_0
R: |-
  CASE
    WHEN $e_0.quota > COALESCE(
      SUM(
        SELECT bill.amount - bill.waived_amount
        FROM $a_0 AS bill
        WHERE bill.account_id == accountId
          AND bill.status == "OPEN"
          AND bill.amount > bill.waived_amount
          AND bill.due_date <= today
          AND bill.priority >= $e_0.minPriority
      ),
      0
    ) THEN COALESCE(
      SUM(
        SELECT bill.amount - bill.waived_amount
        FROM $a_0 AS bill
        WHERE bill.account_id == accountId
          AND bill.status == "OPEN"
          AND bill.amount > bill.waived_amount
          AND bill.due_date <= today
          AND bill.priority >= $e_0.minPriority
      ),
      0
    )
    ELSE $e_0.quota
  END
throws:
  - type: ProfileFetchError
    when: completion.is_throw($e_0, ProfileFetchError)
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
