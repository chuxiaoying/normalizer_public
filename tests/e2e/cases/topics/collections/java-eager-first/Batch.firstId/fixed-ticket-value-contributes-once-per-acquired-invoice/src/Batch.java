class Ticket { int id; }
class Row { Ticket ticket; }
class InvoiceRow { int id; }

class Batch {
    static int firstId(Row[] rows) {
        InvoiceRow[] invoices;
        /* @normalizer-ir invoices = from invoice as i yield { id: i.id } */
        int[] ids;
        /* @normalizer-ir ids = from rows as row yield row.ticket.id */
        if (ids.length < 2) return 0;
        int second = ids[1];
        int total;
        /* @normalizer-ir total = sum from invoices as row yield second */
        return total;
    }
}
