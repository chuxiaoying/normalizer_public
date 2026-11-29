class RoutingRow {
    int baseLimit;
    int reserve;
    int priority;
    int id;
}
class PendingRow {
    int accountId;
    int amount;
}
class AccountRow {
    int accountId;
}
class BillReport {
    static long countAccounts(int fallbackThreshold) {
        // routing_rule.id uniquely breaks all ties in priority.
        RoutingRow[] routes;
        /* @normalizer-ir routes = from routing_rule as r
           order by r.priority, r.id
           yield { baseLimit: r.base_limit, reserve: r.reserve, priority: r.priority, id: r.id } */
        int threshold;
        /* @normalizer-ir threshold = first from routes as route
           yield route.baseLimit + route.reserve else fallbackThreshold */
        PendingRow[] pending;
        /* @normalizer-ir pending = from pending_bill as p
           where p.amount >= threshold
           yield { accountId: p.account_id, amount: p.amount } */
        AccountRow[] posted;
        /* @normalizer-ir posted = from posted_bill as q yield { accountId: q.account_id } */
        long result;
        /* @normalizer-ir result = count distinct union pending.accountId, posted.accountId */
        return result;
    }
}
