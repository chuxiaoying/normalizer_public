import normalizer.intrinsics.N;

class Ticket { int id; }
class Row { @N.Nullable Ticket ticket; }
class Batch {
    static int firstId(Row[] rows) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        try {
            return ids[-1];
        } catch (NullPointerException e) {
            return -2;
        } catch (ArrayIndexOutOfBoundsException e) {
            return -1;
        }
    }
}
