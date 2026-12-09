// 数据源约束：bill.id 是非空唯一主键。
class BillOrderRow {
    int accountId;
    int dueDate;
    int id;
}
class DueDateService {
    static int firstId(int accountId) {
        BillOrderRow[] bills;
        /* @normalizer-ir
           bills = from bill as b
               where b.account_id == accountId
               yield { accountId: b.account_id, dueDate: b.due_date, id: b.id }
        */
        int selected;
        /* @normalizer-ir
           selected = first from bills as row
               order by row.dueDate, row.id
               yield row.id else 0
        */
        return selected;
    }
}
