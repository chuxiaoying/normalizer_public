class AccountRow { int accountId; }
class BillReport {
    static long countAccounts(boolean pickPosted) {
        AccountRow[] pending;
        /* @normalizer-ir pending = from pending_bill as p yield {accountId: p.account_id} */
        AccountRow[] posted;
        /* @normalizer-ir posted = from posted_bill as q yield {accountId: q.account_id} */
        AccountRow[] selected = pending;
        if (pickPosted) selected = posted;
        long count;
        /* @normalizer-ir count = count distinct union selected.accountId, posted.accountId */
        return count;
    }
}
