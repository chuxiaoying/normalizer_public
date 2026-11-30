class DueRow { int priority; int id; int amount; }
class DueDateService {
    static int firstDueDate(int code) {
        DueRow[] rows;
        /* @normalizer-ir rows = from due as d yield {priority: d.priority, id: d.id, amount: d.amount} */
        int fallback = code > 0 ? 20 : 30;
        int first;
        /* @normalizer-ir first = first from rows as row order by row.priority, row.id yield row.amount else fallback */
        return code > 0 ? first : 40;
    }
}
