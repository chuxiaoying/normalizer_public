class Account {
    final int id;
    Account(int id) { this.id = id; }
}
class BillRow { int accountId; int amount; String status; }
class ArrearsService {
    static final ArrearsService INSTANCE = new ArrearsService();
    int positiveTotal(int accountId) {
        Account account = new Account(accountId);
        BillRow[] rows;
        /* @normalizer-ir
           rows = from bill as b
               where b.account_id == accountId and b.status == "OPEN"
               yield {accountId: account.id, amount: b.amount, status: b.status}
        */
        int total = 0;
        /* @normalizer-ir
           total += sum from rows as row
               where row.amount > 0
               yield row.amount + row.accountId
        */
        return total;
    }
}
