// queue.id is an immutable unique primary key.
class QueueRow { int id; int amount; }
class DueDateService {
    static int firstDueDate() {
        QueueRow[] rows;
        /* @normalizer-ir rows = from queue as r yield { amount: r.amount } */
        int amount;
        /* @normalizer-ir amount = first from rows as r order by r.id yield r.amount else 0 */
        return amount;
    }
}
