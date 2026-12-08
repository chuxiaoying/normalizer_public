import normalizer.intrinsics.N;
class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int result;
        /* @normalizer-ir result = first from [0, N.length(ids)) as i where ids[N.length(ids) - 1 - i] > 0 yield ids[N.length(ids) - 1 - i] else -1 */
        return result;
    }
}
