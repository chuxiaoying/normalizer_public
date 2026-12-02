class AccountRow { int accountId; }
class PostedRow { String accountId; }
class BillReport {
    static long countAccounts() {
        AccountRow[] pending;
        /* @normalizer-ir pending = from pending_bill as p yield {accountId: p.account_id} */
        PostedRow[] posted;
        /* @normalizer-ir posted = from posted_bill as q yield {accountId: q.account_id} */
        long count;
        /* @normalizer-ir count = count distinct union pending.accountId, posted.accountId */
        return count;
    }
}
