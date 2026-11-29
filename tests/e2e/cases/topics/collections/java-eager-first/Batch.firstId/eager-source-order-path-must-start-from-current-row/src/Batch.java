import normalizer.intrinsics.N;

class Ticket { int id; }
class Row { @N.Nullable Ticket ticket; }
class Batch {
    static int firstId(Row[] rows, Row replacement) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield replacement.ticket.id
        */
        return ids[0];
    }
}
