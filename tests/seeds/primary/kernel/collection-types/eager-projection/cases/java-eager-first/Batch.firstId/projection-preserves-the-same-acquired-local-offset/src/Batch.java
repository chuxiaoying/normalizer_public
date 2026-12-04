class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows, int offset) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int index = offset;
        return ids[index];
    }
}
