import normalizer.intrinsics.N;
class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int[] same = ids;
        int total;
        /* @normalizer-ir total = count from [0, N.length(same)) */
        return total;
    }
}
