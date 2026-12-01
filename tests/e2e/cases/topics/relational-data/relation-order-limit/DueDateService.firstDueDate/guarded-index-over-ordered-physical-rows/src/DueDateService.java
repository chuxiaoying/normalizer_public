class BillOrderRow { int accountId; int dueDate; int id; }
class DueDateService {
    static int firstDueDate(int accountId) {
        BillOrderRow[] bills;
        /* @normalizer-ir
           bills = from bill as b where b.account_id == accountId
               order by b.due_date, b.id
               yield { accountId: b.account_id, dueDate: b.due_date, id: b.id }
        */
        if (bills.length == 0) return 0;
        return bills[0].dueDate;
    }
}
