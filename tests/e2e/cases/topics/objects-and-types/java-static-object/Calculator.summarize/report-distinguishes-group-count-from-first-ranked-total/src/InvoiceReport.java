// Invoice ids are unique and stable; urgency ranks can tie.
class InvoiceRow { int id; int priority; int amount; String status; }

class Report {
    int value;
    Report(int value) { this.value = value; }
}

class InvoiceReport {
    static Report summarize(boolean byStatus) {
        InvoiceRow[] rows;
        /* @normalizer-ir rows = from invoice as i yield {id: i.id, priority: i.priority, amount: i.amount, status: i.status} */
        if (byStatus) {
            int groups;
            /* @normalizer-ir groups = count groups from rows as row by row.status */
            return new Report(groups);
        }
        int first;
        /* @normalizer-ir first = first from rows as row order by row.priority, row.id yield row.amount else 0 */
        return new Report(first);
    }
}
