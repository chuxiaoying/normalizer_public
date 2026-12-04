class Ticket { int id; }
class Row { Ticket ticket; }
class Batch {
    static int firstId(Row[] rows, boolean take) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int result;
        /* @normalizer-ir result = sum from [0, length(ids)) as i where take == false yield ids[length(ids) - 1 - i] */
        return result;
    }
}
