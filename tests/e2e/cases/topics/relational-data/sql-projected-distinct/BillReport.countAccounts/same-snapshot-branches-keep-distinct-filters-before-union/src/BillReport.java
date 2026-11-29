class BillRow { int accountId; String status; }
class AccountRow { int accountId; }
class BillReport {
    static long countAccounts() {
        BillRow[] bills;
        /* @normalizer-ir bills = from bill as b yield { accountId: b.account_id, status: b.status } */
        AccountRow[] open;
        /* @normalizer-ir open = from bills as b where b.accountId > 0 and b.status == "OPEN" yield { accountId: b.accountId } */
        AccountRow[] held;
        /* @normalizer-ir held = from bills as b where b.status == "HOLD" yield { accountId: b.accountId } */
        long count;
        /* @normalizer-ir count = count distinct union open.accountId, held.accountId */
        return count;
    }
}
