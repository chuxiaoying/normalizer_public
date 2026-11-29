class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows, int[] cap) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int capLength = cap.length;
        if (capLength > ids.length) return -1;
        int result;
        /* @normalizer-ir result = sum from [0, capLength) as i yield ids[i] */
        return result;
    }
}
