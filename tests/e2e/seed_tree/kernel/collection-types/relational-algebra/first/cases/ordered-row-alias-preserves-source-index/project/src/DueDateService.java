class PendingRow { int id; int priority; int amount; }
class DueDateService {
    static int firstDueDate(PendingRow[] pending, int fallback) {
        PendingRow[] ordered;
        /* @normalizer-ir ordered = from pending as r order by r.priority, r.id, r.amount
             yield { id: r.id, priority: r.priority, amount: r.amount } */
        PendingRow[] same = ordered;
        if (same.length == 0) return fallback;
        return same[0].amount;
    }
}
