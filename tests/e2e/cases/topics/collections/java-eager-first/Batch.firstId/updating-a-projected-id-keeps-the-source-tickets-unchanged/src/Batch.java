class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows) {
        int[] ids;
        /* @normalizer-ir ids = from rows as row yield row.ticket.id */
        if (ids.length > 0) {
            ids[0] = 7;
            return ids[0];
        }
        return 7;
    }
}
