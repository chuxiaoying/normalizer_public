// queue.id is an immutable unique primary key; priority may tie.
class QueueRow { int id; int amount; int priority; boolean verified; }
class DueDateService {
    static int firstDueDate() {
        QueueRow[] queueRows;
        /* @normalizer-ir queueRows = from queue as r
           yield { id: r.id, amount: r.amount, priority: r.priority, verified: r.verified } */
        int amount;
        /* @normalizer-ir amount = first from queueRows as r
           order by r.priority, r.verified, r.id yield r.amount else 0 */
        return amount;
    }
}
