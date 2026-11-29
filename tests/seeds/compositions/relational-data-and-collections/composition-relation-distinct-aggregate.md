# 关系投影进入集合后再去重计数

## 设计意图

一次 SQL 查询带回完整的值序列。Java 集合逻辑先排除 null，再按所选字段的值去重，最后统计。去重的是投影值，不是全行、物理账号，也不是查询出现了多少次；输入中的空字符串是已取得且非空的文本。

## 输入原始代码

```java
import java.util.HashSet;
import java.util.List;
import java.util.Set;

class MemoRow { String displayMemo; }

interface BillMapper {
    // SELECT memo AS displayMemo FROM bill WHERE account_id = :accountId.
    // The returned list preserves every matching row and SQL NULL.
    List<MemoRow> read(int accountId);
}

class DistinctMemo {
    private final BillMapper bills;

    DistinctMemo(BillMapper bills) {
        this.bills = bills;
    }

    int count(int accountId) {
        Set<String> values = new HashSet<>();
        for (MemoRow row : bills.read(accountId)) {
            if (row.displayMemo != null) values.add(row.displayMemo);
        }
        return values.size();
    }
}
```

## AI 预处理结果

保留原账号过滤和可空字段，明确写出按该字段执行的聚合。原程序先排除 null，而 SQL 的投影计数定义也跳过 NULL，所以可以交付 `count distinct from … yield expr`。若原程序让 HashSet 保存 null 并计作一个成员，则不能照搬该指令。无其他数据库动作，Mapper 只是装配，不变成业务 P。

```diff
--- a/src/DistinctMemo.java
+++ b/src/DistinctMemo.java
@@ -1,27 +1,17 @@
-import java.util.HashSet;
-import java.util.List;
-import java.util.Set;
+import normalizer.intrinsics.N;

-class MemoRow { String displayMemo; }
-
-interface BillMapper {
-    // SELECT memo AS displayMemo FROM bill WHERE account_id = :accountId.
-    // The returned list preserves every matching row and SQL NULL.
-    List<MemoRow> read(int accountId);
-}
+class MemoRow { @N.Nullable String displayMemo; }

 class DistinctMemo {
-    private final BillMapper bills;
-
-    DistinctMemo(BillMapper bills) {
-        this.bills = bills;
-    }
-
-    int count(int accountId) {
-        Set<String> values = new HashSet<>();
-        for (MemoRow row : bills.read(accountId)) {
-            if (row.displayMemo != null) values.add(row.displayMemo);
-        }
-        return values.size();
+    static int count(int accountId) {
+        MemoRow[] rows;
+        /* @normalizer-ir
+           rows = from bill as b
+               where b.account_id == accountId
+               yield { displayMemo: b.memo }
+        */
+        int result;
+        /* @normalizer-ir result = count distinct from rows as row yield row.displayMemo */
+        return result;
     }
 }
```

## 归一化最终结果

```yaml
schema: normalizer.pers/1
entry: { function: src/DistinctMemo.java#DistinctMemo.count, returns: number }
P:
  parameters:
    accountId: { position: 0, type: number }
E:
  bill:
    kind: table
    source: bill
    columns: { account_id: number, memo: 'text?' }
R: SELECT COUNT(DISTINCT bill.memo) FROM bill WHERE bill.account_id == accountId
```

本账号对应投影 `[null, "A", "A", "", null]` 时，去重后计 2（`"A"` 与空字符串）；不去重但仍排除 null 计 3；换成另一物理列 `audit_memo` 后必须改读该列，不继续用 `memo` 的值。空集和只有 NULL 的集合都返回 0。

**布尔列也是值，不是过滤指令。** 把投影换成已声明的非空 `boolean enabled` 后，普通计数统计取得的全部布尔值；去重计数统计实际出现的真假种类。`[false, false, true]` 的普通计数为 3，去重计数为 2；先筛选 `enabled == false`，仍计入 false 这一种，不把它当成 null。行内改用 `let state = row.enabled` 不改变投影身份。若列只在 `enabled == true` 的筛选条件里使用，E 仍应声明布尔字段；不能因为后续投影的是数值列就删掉这个依赖。同一表列不能在另一个投影里被重新声明为 number。

同一个投影计数也能直接读 P 已交付的 `Flag[] rows`。结果写成 `COUNT(DISTINCT r.enabled FROM rows AS r)`，不会为它虚构表或环境读取。改名源码里的行变量不改变输出；若 P 恰好已声明名为 `r` 的业务参数，则生成别名写 `r_`，筛选中的裸 `r` 仍引用该业务参数。
