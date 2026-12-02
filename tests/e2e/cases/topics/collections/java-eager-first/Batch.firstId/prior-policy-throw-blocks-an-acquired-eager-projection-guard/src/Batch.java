import normalizer.intrinsics.N;

class Ticket { int id; }
class Row { @N.Nullable Ticket ticket; }

class Batch {
    static int firstId(Row[] rows, boolean primary, boolean blockedPrimary, boolean blockedBackup) {
        boolean blocked = (primary && blockedPrimary) || (!primary && blockedBackup);
        if (primary) {
            if (blockedPrimary) throw new IllegalArgumentException();
        } else {
            if (blockedBackup) throw new IllegalArgumentException();
        }
        if (blocked) {
            int[] ids = new int[0];
            /* @normalizer-ir ids = from rows as row yield row.ticket.id */
            return ids[0];
        }
        return -1;
    }
}
