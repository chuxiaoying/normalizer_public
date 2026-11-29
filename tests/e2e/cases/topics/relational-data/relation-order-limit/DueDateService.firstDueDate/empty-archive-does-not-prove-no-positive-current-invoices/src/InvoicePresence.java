import normalizer.intrinsics.N;

// Each source's id is a stable unique row identifier.
class ArchiveRow { int id; }
class InvoiceRow { int id; int amount; }

class InvoicePresence {
    static boolean clear() {
        ArchiveRow[] archive;
        /* @normalizer-ir archive = from invoice_archive as row yield {id: row.id} */
        InvoiceRow[] current;
        /* @normalizer-ir current = from invoice as row where row.amount > 0 yield {id: row.id, amount: row.amount} */
        @N.Nullable ArchiveRow seenArchive;
        /* @normalizer-ir seenArchive = first from archive as row order by row.id yield row else null */
        @N.Nullable InvoiceRow seenInvoice;
        /* @normalizer-ir seenInvoice = first from current as row order by row.id yield row else null */
        return seenArchive == null & seenInvoice == null;
    }
}
