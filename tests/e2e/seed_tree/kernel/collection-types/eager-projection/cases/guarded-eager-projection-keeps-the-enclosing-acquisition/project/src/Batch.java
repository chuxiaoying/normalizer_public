class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows, boolean enabled) {
        if (!enabled) return -1;
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int total;
        /* @normalizer-ir total = count from [0, length(ids)) */
        return total;
    }
}
