# 按键连接

**测试意图分类**　内核-关系数据读写-按键连接

依据账户键把两张表配对，每个匹配行对各贡献一次计数。

## 原程序

```java
class AccountJoinRow { int id; }
class BillJoinRow { int account_id; String status; }
class JoinService {
    static int openBillCount(int accountId) {
        AccountJoinRow[] accounts;
        /* @normalizer-ir
           accounts = from account as row yield { id: row.id }
        */
        BillJoinRow[] bills;
        /* @normalizer-ir
           bills = from bill as row yield { account_id: row.account_id, status: row.status }
        */
        int count;
        /* @normalizer-ir
           count = count from accounts as a
               join bills as b on a.id == b.account_id
               where a.id == accountId and b.status == "OPEN"
        */
        return count;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/relational-data/java-join.md)。本主例选取的正式入口是 `src/JoinService.java#JoinService.openBillCount`。

[JoinService.java](original/src/JoinService.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/JoinService.java#JoinService.openBillCount
  returns: number
P:
  parameters:
    accountId:
      position: 0
      type: number
E:
  account:
    kind: table
    source: account
    columns:
      id: number
  bill:
    kind: table
    source: bill
    columns:
      account_id: number
      status: text
R: |-
  COALESCE(
    SUM(
      SELECT 1
      FROM account AS a
      JOIN bill AS b ON a.id == b.account_id
      WHERE a.id == accountId
        AND b.status == "OPEN"
    ),
    0
  )
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
