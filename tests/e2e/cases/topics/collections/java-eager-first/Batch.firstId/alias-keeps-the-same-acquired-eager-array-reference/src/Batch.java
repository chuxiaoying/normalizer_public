import normalizer.intrinsics.N;

class Ticket {
    int id;
}

class Row {
    @N.Nullable Ticket ticket;
}

class Batch {
    static boolean firstId(Row[] rows) {
        int[] ids;
        /* @normalizer-ir
           ids = from rows as row yield row.ticket.id
        */
        int[] alias = ids;
        return alias == ids;
    }
}
