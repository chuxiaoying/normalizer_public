import normalizer.intrinsics.N;

class Ticket { int id; }
class Row { @N.Nullable Ticket ticket; }
class Batch {
    static int firstId(Row[] rows, boolean selected) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        if (!selected) return 7;
        try {
            return ids[-1];
        } catch (ArrayIndexOutOfBoundsException e) {
            return -1;
        }
    }
}
