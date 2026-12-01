# Hello World：关系排序、LIMIT 和空结果默认值

## 设计意图

关系格式化也验收作用域：数组首项如果有筛选或局部排序，不能退回无条件读取下标零；纯布尔守卫和已取得的外部比较阈值保留各自来源，不被重命名成物理列。

检验过滤、排序、截断和空结果缺省的先后关系。空集与有命中但值为零不同；移动排序或改方向会改变首项，不能按输出外观合并。行投影可包含局部参数或计算值；只有真实读取的物理列进入 E，未用的投影不新增表列，也不能替换筛选引用的物理列。交换等值筛选的两侧不改变取得范围。查询内的逐行绑定用于表达式，不是新列或 P；将选中行的到期日加一，不能改变排序先后或空集缺省。即使某个文本列只在 WHERE 中读取而不投影，它仍是 E 中依赖的物理列；筛选须早于排序和取首项。用单键排序会选择不同的首行但不改变投影；来自后续关系步骤的额外数值界限也必须先于 LIMIT。

## 输入原始代码

从账单关系中按到期日和主键选择最早一行。来源表的物理约束是 `bill.id` 为非空唯一主键；这不是从列名、`int` 类型或一次样例数据推断出来的。三个字段都是非空业务整数；没有匹配行时返回零。

```java
// 数据源约束：bill.id 是非空唯一主键。
class BillOrderRow {
    int accountId;
    int dueDate;
    int id;
}
class DueDateService {
    static int firstDueDate(int accountId) {
        BillOrderRow[] bills;
        /* @normalizer-ir
           bills = from bill as b
               where b.account_id == accountId
               yield { accountId: b.account_id, dueDate: b.due_date, id: b.id }
        */
        int dueDate;
        /* @normalizer-ir
           dueDate = first from bills as row
               order by row.dueDate, row.id
               yield row.dueDate else 0
        */
        return dueDate;
    }
}
```

## AI 预处理结果

**原样通过。** 局部关系 IR 已经保留排序键、首项选择和空结果默认值。AI 不把排序改成字符串比较，也不把首项改成无序任意选择。

**预处理要点**：关系首项的稳定顺序是业务语义，必须由 `ORDER BY` 和 `LIMIT 1` 一起表达，不能只保留“取一行”。

## 归一化最终结果

```yaml
schema: normalizer.pers/1

entry:
  function: src/DueDateService.java#DueDateService.firstDueDate
  returns: number

P:
  parameters:
    accountId: { position: 0, type: number }

E:
  bill:
    kind: table
    source: bill
    columns:
      account_id: number
      due_date: number
      id: number

R: |-
  COALESCE(
    FIRST(bill.due_date
      FROM bill
      WHERE bill.account_id == accountId
      ORDER BY bill.due_date, bill.id
    ),
    0
  )
```

**PERS 验收要点**：排序和 LIMIT 共同决定取得哪一行，空集默认值属于正常业务结果，不能被省略或改成异常。

输入账户 7 有两张账单 `(id=1, due_date=20)`、`(id=2, due_date=10)`，另一账户有一张到期日为 1 的账单。按到期日优先返回 10，按主键优先返回 20，查询不存在的账户返回 0。两行到期日相同时，唯一的主键仍决定先后；这个标量只返回到期日，无法从值区分两行，因此测试另外逐项核对 PERS 中的 ORDER BY。只按主键排序的变体仍有全序，只改变排序，不改变投影。如果更换数据源而没有主键唯一性的证据，则不能把会返回不同值的并列行描述成稳定首行。

查询局部名只在本条查询里绑定。预处理新引入计算名时选不冲突的名称，不改变账户输入或行别名的原绑定；若交付后名称无法唯一解析，按 [AI-11](../../../../design/chapters/04-AI救赎.md#ai-11-分析副本先通过静态校验) 报实际的绑定问题。行内计算只进入选中行的投影。

**有序首项也能取得布尔值。** 在同样按优先级、唯一 id 排序的已取得行中，`first … yield row.enabled else true` 只在没有任何行时返回 true；选到的非空 false 必须原样返回。先选记录、检查是否为空、再返回它的同一字段，与直接投影给出同一个完整 PERS。若行来自 P 里已取得的记录数组，则按该数组排序投影，不另造 E 表。缺省值必须与投影类型一致；如果布尔比较可能得到 SQL UNKNOWN，不能把它直接交成非空布尔投影并用空集缺省顶替。

**先排除空值，再投影布尔比较。** 对可空文本 `memo`，先在同一批行上筛选 `memo IS NOT NULL`，再按 `priority`、唯一主键 `id` 排序，选首行并投影 `memo == "go"`。筛选后比较只会得到真或假；没有行时才使用 `true` 兜底。例：`[(1, null), (2, "stop")]` 返回 false，`[(1, null)]` 返回 true。保留原来的筛选和排序，不能仅凭字段声明可空而把已经排除空值的比较当作 SQL UNKNOWN。

### 只在使用有序首项的路径化简缺省值

表 `due` 在选择返回路径前已经取数。有序首项的缺省值是 `code > 0 ? 20 : 30`，但只有 `code > 0` 的路径才使用首项结果。该路径若无匹配行取 20；另一条路径直接返回 40，不使用缺省值 30。仍保留较早取得的 `due`，以及按 `priority`、`id` 选择首项的顺序。

**选中行不能增加来源没有的字段。** 查询只投影 `id` 和 `amount`，后续选择的记录若声明了额外 `title` 并尝试读取它，必须在选中行交接时拒绝；不能把缺失字段当成 null 或等到读取才猜测。已有字段、空集兜底及有序取行仍按原合同执行。

**有序行的局部别名。** 已取得的记录数组按 `priority`、`id`、`amount` 排序并投影后，局部变量只给同一批有序行另取名字。别名为空时返回原有 fallback，否则读取它的第零行金额；完整 PERS 与直接使用原绑定相同，不新增一次读取，也不更改排序。

**物理表有序行的第零项。** 同一账户的账单按到期日和唯一 id 排序并投影，空时返回 0，否则读第零行到期日。该入口与上面的有序 `first … else 0` 使用同一批账单，完整 PERS 保持同一查询、顺序及缺省值。
