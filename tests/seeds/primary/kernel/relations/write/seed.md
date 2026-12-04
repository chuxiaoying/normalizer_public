# 关系写入与回执

**测试意图分类**　内核-关系数据读写-关系写入与回执

删除只作用于指定账户的已关闭记录；成功取本次实际受影响的行数，失败按写入合同完成。

## 原程序

```java
class DatabaseWriteError extends RuntimeException {}

class CleanupService {
    static int removeClosed(int accountId) {
        int affected;
        /* @normalizer-ir
           affected = delete from bill as b
               where b.account_id == accountId and b.status == "CLOSED"
               returning affected_rows
               atomic throws DatabaseWriteError
        */
        return affected;
    }
}
```

## 预处理结果

[旧种子的原程序与预处理对照](../../../../topics/relational-data/java-delete.md)。本主例选取的正式入口是 `src/CleanupService.java#CleanupService.removeClosed`。

[CleanupService.java](original/src/CleanupService.java)

## 预期 PERS

```yaml
schema: normalizer.pers/1
entry:
  function: src/CleanupService.java#CleanupService.removeClosed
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
      status: text
S:
  - sql: |-
      DELETE FROM bill
      WHERE bill.account_id = accountId
        AND bill.status = 'CLOSED'
    returns: number
    result: $e_0
R: $e_0
throws:
  - type: DatabaseWriteError
    when: completion.is_throw($e_0, DatabaseWriteError)
```

[正式主用例](original/case.yaml) · [扩散规则](../../../../seed-tree.yaml)
