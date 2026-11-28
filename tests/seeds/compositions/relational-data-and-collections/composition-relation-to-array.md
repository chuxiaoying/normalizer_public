# 有序 SQL 投影进入数组，再读取指定位置

## 设计意图

同一次查询交付的是已有次序的整份行数组。Java 按真实下标读取其中一行，再求它的可空字段。外部查询负责行的次序与内容，宿主负责下标和越界；不能取另一个位置、不能把选中行的 NULL 当成没有行，也不能把 Java 越界改成正常返回 null。

## 输入原始代码

```java
import java.util.List;

class MemoSlot {
    int id;
    int priority;
    String memo;
}

interface BillMapper {
    // SELECT id, priority, memo FROM bill WHERE account_id = :accountId
    // ORDER BY priority, id. bill.id is a non-null unique primary key.
    // The result is materialized in that order; memo may be SQL NULL.
    List<MemoSlot> read(int accountId);
}

class OrderedMemo {
    private final BillMapper bills;

    OrderedMemo(BillMapper bills) {
        this.bills = bills;
    }

    String atOffset(int accountId) {
        MemoSlot[] rows = bills.read(accountId).toArray(new MemoSlot[0]);
        return rows[1].memo;
    }
}
```

## AI 预处理结果

将 SQL 和列表物化交给局部关系投影；在投影中保留排序键、物理唯一键证据和 nullable 字段。宿主的 `rows[1].memo` 完全不改，内核负责执行。在此例中 `bill.id` 是来源合同给出的非空唯一主键，不是从名字猜测。

```diff
--- a/src/OrderedMemo.java
+++ b/src/OrderedMemo.java
@@ -1,27 +1,21 @@
-import java.util.List;
+import normalizer.intrinsics.N;

 class MemoSlot {
     int id;
     int priority;
-    String memo;
-}
-
-interface BillMapper {
-    // SELECT id, priority, memo FROM bill WHERE account_id = :accountId
-    // ORDER BY priority, id. bill.id is a non-null unique primary key.
-    // The result is materialized in that order; memo may be SQL NULL.
-    List<MemoSlot> read(int accountId);
+    @N.Nullable String memo;
 }

 class OrderedMemo {
-    private final BillMapper bills;
-
-    OrderedMemo(BillMapper bills) {
-        this.bills = bills;
-    }
-
-    String atOffset(int accountId) {
-        MemoSlot[] rows = bills.read(accountId).toArray(new MemoSlot[0]);
+    @N.Nullable
+    static String atOffset(int accountId) {
+        MemoSlot[] rows;
+        /* @normalizer-ir
+           rows = from bill as b
+               where b.account_id == accountId
+               order by b.priority, b.id
+               yield { id: b.id, priority: b.priority, memo: b.memo }
+        */
         return rows[1].memo;
     }
 }
```

## 归一化最终结果

```yaml
schema: normalizer.pers/1
entry: { function: src/OrderedMemo.java#OrderedMemo.atOffset, returns: 'text?' }
P:
  parameters:
    accountId: { position: 0, type: number }
E:
  bill:
    kind: table
    source: bill
    columns: { account_id: number, id: number, priority: number, memo: 'text?' }
R: (SELECT bill.memo FROM bill WHERE bill.account_id == accountId ORDER BY bill.priority, bill.id)[1]
throws:
  - type: java.lang.ArrayIndexOutOfBoundsException
    when: |-
      2 > COALESCE(
        SUM(
          SELECT 1
          FROM bill
          WHERE bill.account_id == accountId
        ),
        0
      )
```

非零下标保留在整个有序投影之后。下标 0 的正常值按有序序列规范写为 FIRST，并仍单列空集越界；负下标是业务越界，不是假缺省；未交付来源次序的准备稿不应猜测哪一行位于指定下标。

**判别输入**：账号 7 有两行：`(id=1, priority=5, memo=null)`、`(id=2, priority=1, memo="A")`。按 priority 再按 id 排序时，下标 1 正常返回 null；把 id 提到第一排序键时，下标 1 正常返回 "A"。只保留一行或没有行时是越界，而不是这两种正常值之一。输入中其他账号的行不进入本账号数组。

**长度数的是已经物化的行。** 账号 7 的匹配结果有两行时，即使其中一行 memo 为 null，`rows.length` 仍为 2；排序不改变行数，也不发起第二次查询。若源码先检查 `rows.length <= 1` 并返回 `"missing"`，余下路径取第 1 项已证明不越界。实际选中行的 memo 仍按原值返回，包括 SQL NULL，不能把它和 `"missing"` 合并。

把整份数组赋给同类型的局部变量，或把已经选中的第 1 项绑定给同类型的局部变量，都不改变来源。前者没有第二次物化或查询；后者没有重新按位置取另一个行。可空字段和越界仍与直接写法一致。

**下标从实际已取得的精确整数来。** 对同一已取得并有稳定顺序的行数组，入口下标 `offset` 或它的局部别名直接选该位置，不能把未知下标当成第零项，也不重新查询。正常完成时返回所选行的可空 memo；负下标与不小于行数的下标都是原生越界异常。若源码已提前排除这两个条件，就不发布一条不可能发生的异常。没有闭合的行顺序时，提供下标也不能补出顺序。

**同一已取得数组的完整边界只定形一次。** 对已经取得且有稳定顺序的数组，`offset < 0 || offset >= rows.length` 与 `offset >= 0 && offset < rows.length` 互补。后一写法把两个返回臂对应交换后，两者选中完全相同的行或缺省。先比较长度再比较负下标、给已取得的长度取别名、或用两个先后判断分别返回同一个缺省，也得到同一 PERS。这里没有重复取得数组，也没有在另一条路径提前查询；只有已取得的同一快照才能支持这一步。

将直接返回 `rows.length` 改成区间计数 `count from [0, length(rows))`，仍使用同一份已物化行数组的自然数长度。它不是对任意 SQL SUM 假定非负；这里每个已取得的位置贡献恰好 1，数组里的可空字段不参与计数。给 rows 起一个同类型局部别名，仍只保留一次表来源。
