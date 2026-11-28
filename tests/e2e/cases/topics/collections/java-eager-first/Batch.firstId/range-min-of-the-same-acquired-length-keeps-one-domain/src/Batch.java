class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int total;
        /* @normalizer-ir total = count from [0, min(length(ids), length(ids))) */
        return total;
    }
}
