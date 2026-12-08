import normalizer.intrinsics.N;
class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows) {
        if (rows.length < 2) return 0;
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int result;
        /* @normalizer-ir result = sum from [0, N.length(ids)) as i where i > 1 yield ids[1] */
        return result;
    }
}
