import normalizer.intrinsics.N;

class DbFailure extends RuntimeException {}
// Invoice ids are unique and stable; invoiceId is a new id on successful insertion.
class InvoiceRow { int id; int amount; }

class Snapshot {
    static boolean delta(int invoiceId, int amount) throws DbFailure {
        InvoiceRow[] original;
        /* @normalizer-ir original = from invoice as row yield {id: row.id, amount: row.amount} */
        @N.Nullable InvoiceRow before;
        /* @normalizer-ir before = first from original as row order by row.id yield row else null */
        int inserted;
        /* @normalizer-ir inserted = insert into invoice values { id: invoiceId, amount: amount }
            returning affected_rows atomic throws DbFailure */
        InvoiceRow[] updated;
        /* @normalizer-ir updated = from invoice as row where row.amount > 0 yield {id: row.id, amount: row.amount} */
        boolean firstIsLarge;
        /* @normalizer-ir firstIsLarge = first from updated as row order by row.id yield row.amount > 10 else false */
        return before == null & !firstIsLarge;
    }
}
