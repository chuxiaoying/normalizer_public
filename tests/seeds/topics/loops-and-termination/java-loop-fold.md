# Hello World：for-each 折叠为关系聚合

## 设计意图

检验 for-each 的逐行观察到关系聚合的等价性。空集合取初值，非空集合按真实参与项累积；修改过滤或投影必须改变相应依赖，不能只看循环初值。

## 输入原始代码

这个案例展示 AI 预处理如何用一次求和替换 `for-each`。循环从 Mapper 调用取得账单，在服务方法内只筛选并累加正金额。

```java
import java.util.List;
import org.apache.ibatis.annotations.Select;

class ArrearsService {
    private final BillMapper billMapper;

    ArrearsService(BillMapper billMapper) {
        this.billMapper = billMapper;
    }

    int positiveTotal(int accountId) {
        int total = 0;

        for (BillRow row : billMapper.selectOpenBills(accountId)) {
            if (row.amount > 0) {
                total += row.amount;
            }
        }

        return total;
    }
}

interface BillMapper {
    @Select("""
        SELECT account_id AS accountId,
               amount,
               status
        FROM bill
        WHERE account_id = #{accountId}
          AND status = 'OPEN'
    """)
    List<BillRow> selectOpenBills(int accountId);
}

class BillRow {
    int accountId;
    int amount;
    String status;
}
```

源码中的 `for` 具有明确的集合折叠语义。Mapper 查询是只读关系来源，数据库驱动和 Mapper 实现不属于本案例观察范围。

## AI 预处理结果

AI 将原 SQL 的账户筛选、状态筛选和字段投影绑定到查询位置的 `rows`。循环位置只描述对这些行的正金额累加。

分析代码以 `ArrearsService.INSTANCE` 定位同一个入口方法；Mapper 调用在原观察处交为关系读取，行数组只承载同一批行。

```diff
--- a/src/ArrearsService.java
+++ b/src/ArrearsService.java
@@ -1,40 +1,25 @@
-import java.util.List;
-import org.apache.ibatis.annotations.Select;
-
 class ArrearsService {
-    private final BillMapper billMapper;
-
-    ArrearsService(BillMapper billMapper) {
-        this.billMapper = billMapper;
-    }
+    static final ArrearsService INSTANCE = new ArrearsService();

     int positiveTotal(int accountId) {
         int total = 0;
-
-        for (BillRow row : billMapper.selectOpenBills(accountId)) {
-            if (row.amount > 0) {
-                total += row.amount;
-            }
-        }
-
+        BillRow[] rows;
+        /* @normalizer-ir
+           rows = from bill as b
+               where b.account_id == accountId and b.status == "OPEN"
+               yield { accountId: b.account_id, amount: b.amount, status: b.status }
+        */
+        /* @normalizer-ir
+           total += sum from rows as row
+               where row.amount > 0
+               yield row.amount
+        */
         return total;
     }
-}
-
-interface BillMapper {
-    @Select("""
-        SELECT account_id AS accountId,
-               amount,
-               status
-        FROM bill
-        WHERE account_id = #{accountId}
-          AND status = 'OPEN'
-    """)
-    List<BillRow> selectOpenBills(int accountId);
 }

 class BillRow {
     int accountId;
     int amount;
     String status;
 }
```

求和在空集上贡献零。内核通过 `rows` 合并两处筛选，再结合 Java 中的初值和返回语句推导 `R`。

**预处理要点**：AI 负责闭合 SQL 与未知次数循环各自的语义；语言解析器读取保留的 Java，内核依据交付的语义组合初值、局部结果与返回值。不能为迁就现有输入能力，把数据库查询结果改成新的入口参数。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/ArrearsService.java#ArrearsService.INSTANCE.positiveTotal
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
      amount: number
      status: text

R: |-
  COALESCE(
    SUM(
      SELECT bill.amount
      FROM bill
      WHERE bill.account_id == accountId
        AND bill.status == "OPEN"
        AND bill.amount > 0
    ),
    0
  )
```

这个案例没有 `S`。只读关系进入 `E` 和 `R`，`for-each` 的执行次数不会进入内核执行路径。

**PERS 验收要点**

- 数据来源应保持业务身份。数据库表不能因实现适配需要而变成调用参数或内存状态；可靠的来源绑定是完整归一化的前提。
- 已有集合求和能力需要与真实业务来源接通。同一筛选与聚合规则应不受 SQL、循环或集合链的实现分工影响；把 `amount > 0` 移到 SQL 应保持业务表达，改成 `amount >= 10` 才改变规则。

**整数区间对照。** 跳过小于 1 的索引、在索引大于 300 时结束，只改变参与项的区间，不需要保留循环状态。

```diff
 class RangeFold {
     static int total(int hi) {
-        int total = 0;
-        for (int i = 0; i < hi; i++) {
-            if (i < 1) continue;
-            if (i > 300) break;
-            total += i;
-        }
+        int total;
+        /* @normalizer-ir total = sum from [1, min(hi, 301)) */
         return total;
     }
 }
```

`hi = 1` 时为空，得 0；`hi = 2` 得 1；`hi = 301` 及更大的值都得 45150。内核不能为了化简而枚举上界之前的每个前缀，也不能因为旧指令的枚举预算而拒绝这个区间。直接求和与无过滤的恒等投影同形。另一个变体 `sum from [1, 4) as i yield i * i` 得 14，不得当作恒等投影。

**保留精确聚合。** 符号区间 `[1, hi)` 中只加 `i > threshold` 的平方时，保留筛选；`hi = 5, threshold = 2` 得 25。对每项取三次方时不套二次化简，保留精确聚合；`hi = 4` 得 36，空区间得 0。

**二次式的三类项都参与求和。** 对 `[-2, 4)` 上的 `i * i - 3 * i + 5` 求和，平方项合计 19，一次项合计 -9，常数项合计 30，结果为 40。将同一个投影应用到空区间 `[4, -2)`，三类项都没有取值，结果为 0。

在同一非空区间仅投影 `3 * i + 5` 时，一次项合计 9，常数项合计 30；没有平方项，结果为 39。

在 `[1, hi)` 上用 `where i > floor and i < ceiling` 时，每个取值必须同时通过两条界限。给定 `hi = 8, floor = 2, ceiling = 5`，只留下 3 和 4，和为 7；两条界限互相矛盾则没有命中项，和为 0。

**区间边界沿用已证明的非空条件。** 可空数组先在 `values == null` 时返回 0，余下路径才计算 `count from [0, length(values))`。非空路径的结果是数组长度，空路径不读取长度；换成 `min(length(values), length(values))` 也不改变结果。移除非空证明则预处理合同不闭合，不能凭空用 0 代替缺失的长度。

投影若是已经取得且与位置无关的 `amount`，`[1, 4)` 上的求和就是 `amount * 3`。计数的上界若已经写成 `max(hi, 0)`，从 0 到该上界（不含）正好有该值那么多项，和直接对 `[0, hi)` 计数共用一个 CASE，不再套一层正数判断。

**重复钳制不改变计数。** `count from [0, max(max(hi, 0), 0))` 中，内层已保证上界非负，外层再取同一零与它的最大值不会改变上界。这个入口与 `count from [0, max(hi, 0))` 共用完整预期：`hi > 0` 时结果为 `hi`，否则为 0。不能再保留一项依赖内层 CASE 的冗余守卫。

**不可达的负数臂不否定非负上界。** `count from [0, max(-3, 0))` 与换边后的 `count from [0, max(0, -3))` 都为空，完整 R 为 0，没有参数、环境读取、动作或异常。前者的负数候选不会命中，后者的负数缺省不会命中；不能在已经为空的候选域上要求负数本身非负。与 `count from [0, max(-3, 4))` 返回 4 对照，不能把所有带负数的边界都判成空集。

**投影读取已创建的局部记录。** 在同一个账户、OPEN 状态、正金额筛选合同下，每笔贡献改为 `row.amount + row.accountId`。局部 `Account account = new Account(accountId)` 只保存已取得的入口值，查询投影中的 `account.id` 因此仍是原 accountId，不是当前表别名下的物理列。直接投影 accountId 与投影该局部记录的 id 应得到同一完整 PERS：只声明 bill 的 account_id、amount、status 三列，按原筛选求 `bill.amount + accountId` 的和，空集为 0，不新增 E 或 S。SE-01 要求执行真实的创建与字段读取，RA-02 保留扩展句的绑定；不能把一个合法的本地字段读取拒绝为“不够不可变”。例：账户 7 有两笔 OPEN 正金额 5、2 时结果为 21；非正金额、其他账户、CLOSED 账单不贡献。
