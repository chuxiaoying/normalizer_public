class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows) {
        int[] ids;
        /* @normalizer-ir ids = from rows as row yield row.ticket.id */
        if (ids.length > 0) {
            int before = rows[0].ticket.id;
            ids[0] = 7;
            return ids[0] + (rows[0].ticket.id - before);
        }
        return -1;
    }
}
