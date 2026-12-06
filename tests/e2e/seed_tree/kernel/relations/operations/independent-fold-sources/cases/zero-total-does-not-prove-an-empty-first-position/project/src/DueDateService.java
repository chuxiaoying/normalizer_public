// Compare all projected fields, so rows tied on every key have the same observed amount.
class PendingRow { int id; int priority; int amount; }
class DueDateService {
    static int firstDueDate(PendingRow[] pending, int fallback) {
        PendingRow[] ordered;
        /* @normalizer-ir ordered = from pending as r order by r.priority, r.id, r.amount
             yield { id: r.id, priority: r.priority, amount: r.amount } */
        int total;
        /* @normalizer-ir total = sum from ordered as r yield r.amount */
        if (total == 0) return fallback;
        return ordered[0].amount;
    }
}
