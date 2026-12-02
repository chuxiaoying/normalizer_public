class AccountRow { int accountId; }
class BillReport {
    static long submittedCount() {
        AccountRow[] rows;
        /* @normalizer-ir rows = from submitted as p yield {accountId: p.accountId} */
        long total;
        /* @normalizer-ir total = count from rows as p */
        return total;
    }
    static long countAccounts(AccountRow[] submitted) {
        long prior = submittedCount();
        AccountRow[] posted;
        /* @normalizer-ir posted = from posted_bill as p yield {accountId: p.accountId} */
        AccountRow[] candidates;
        /* @normalizer-ir candidates = from submitted as q yield {accountId: q.accountId} */
        long count;
        /* @normalizer-ir count = count distinct union posted.accountId, candidates.accountId */
        return prior + count;
    }
}
