class AccountRow { int accountId; }
class BillReport {
    static long countAccounts(AccountRow[] submitted) {
        return count(submitted);
    }
    static long count(AccountRow[] supplied) {
        AccountRow[] physical;
        /* @normalizer-ir physical = from submitted as p yield {accountId: p.account_id} */
        AccountRow[] candidates;
        /* @normalizer-ir candidates = from supplied as q yield {accountId: q.accountId} */
        long total;
        /* @normalizer-ir total = count distinct union candidates.accountId, physical.accountId */
        return total;
    }
}
