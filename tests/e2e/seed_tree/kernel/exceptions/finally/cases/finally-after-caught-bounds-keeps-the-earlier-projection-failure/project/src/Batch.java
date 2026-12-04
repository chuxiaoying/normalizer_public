import normalizer.intrinsics.N;

class Ticket { int id; }
class Row { @N.Nullable Ticket ticket; }
class Batch {
    static int firstId(Row[] rows, boolean replace) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        try {
            return ids[-1];
        } catch (ArrayIndexOutOfBoundsException e) {
            return -1;
        } finally {
            if (replace) return 8;
        }
    }
}
