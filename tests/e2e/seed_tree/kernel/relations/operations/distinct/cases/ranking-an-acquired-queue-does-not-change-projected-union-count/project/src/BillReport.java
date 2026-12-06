class PendingRow { int accountId; int priority; int id; }
class PostedRow { int accountId; }

class BillReport {
    static long countAccounts(int regionId) {
        // The pending queue is ordered by priority with unique stable ids.
        PendingRow[] pending;
        /* @normalizer-ir
           pending = from pending_bill as p
               where p.region_id == regionId
               order by p.priority, p.id
               yield { accountId: p.account_id, priority: p.priority, id: p.id }
        */
        PostedRow[] posted;
        /* @normalizer-ir posted = from posted_bill as q yield { accountId: q.account_id } */
        long accounts;
        /* @normalizer-ir accounts = count distinct union pending.accountId, posted.accountId */
        return accounts;
    }
}
