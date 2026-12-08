import normalizer.intrinsics.N;

class Ticket { int id; }
class Envelope { @N.Nullable Ticket ticket; }
class Row { @N.Nullable Envelope envelope; }
class Batch {
    static int firstId(Row[] rows) {
        int[] ids;
        /* @normalizer-ir ids = from rows as row yield row.envelope.ticket.id */
        return ids[0];
    }
}
