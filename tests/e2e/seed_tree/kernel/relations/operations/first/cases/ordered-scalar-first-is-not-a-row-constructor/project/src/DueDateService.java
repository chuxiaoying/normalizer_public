// 数据源约束：bill.id 是非空唯一主键。
class BillRow { int id; int priority; } class Score { int priority; } class DueDateService { static int firstDueDate(int accountId) {
BillRow[] bills;
/* @normalizer-ir bills = from bill as b where b.account_id == accountId yield { id: b.id, priority: b.priority } */
Score current;
/* @normalizer-ir current = first from bills as row order by row.priority, row.id yield row.priority else 0 */
return current.priority; } }
