class Ticket { int id; }
class Row { Ticket ticket; }

class CanonicalPick {
    static boolean total(Row[] rows) {
        if (rows.length > 0) return false;
        int[] ids;
        /* @normalizer-ir ids = from rows as row yield row.ticket.id */
        int picked;
        /* @normalizer-ir picked = choose from ids else 0 */
        return picked == 0;
    }
}
