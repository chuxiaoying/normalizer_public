class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows) {
        if (rows.length < 3) return 0;
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int result;
        /* @normalizer-ir result = sum from [1, 3) as i yield ids[i] */
        return result;
    }
}
