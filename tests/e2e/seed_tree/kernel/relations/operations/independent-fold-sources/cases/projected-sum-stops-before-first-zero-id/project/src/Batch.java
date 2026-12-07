import normalizer.intrinsics.N;
class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int end;
        /* @normalizer-ir end = first from [0, N.length(ids)) as i where ids[i] == 0 yield i else N.length(ids) */
        int result;
        /* @normalizer-ir result = sum from [0, end) as i yield ids[i] */
        return result;
    }
}
