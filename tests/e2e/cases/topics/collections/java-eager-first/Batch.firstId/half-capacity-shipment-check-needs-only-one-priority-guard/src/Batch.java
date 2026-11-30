class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows, int[] cap, boolean priority) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int required = cap.length / 2;
        if (required > ids.length || (ids.length >= required && priority)) return -1;
        return 8;
    }
}
