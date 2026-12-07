import normalizer.intrinsics.N;
class Ticket { int id; }
class Row { Ticket ticket; boolean take; }
class Batch {
    static int firstId(Row[] rows) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int result;
        /* @normalizer-ir result = sum from [0, N.length(ids)) as i where rows[i].take == false yield ids[i] */
        return result;
    }
}
