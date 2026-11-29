// queue.id is an immutable unique primary key.
class QueueRow { int id; }
class DueDateService {
    static String firstDueDate(String accountLabel) {
        QueueRow[] rows;
        /* @normalizer-ir rows = from queue as r yield { id: r.id } */
        String selected;
        /* @normalizer-ir selected = first from rows as r order by r.id yield accountLabel else accountLabel */
        return selected;
    }
}
