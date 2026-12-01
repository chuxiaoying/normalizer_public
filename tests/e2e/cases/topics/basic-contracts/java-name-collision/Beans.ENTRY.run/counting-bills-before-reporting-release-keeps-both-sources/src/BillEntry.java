import normalizer.intrinsics.N;

class BillRow { int id; }

class BillEntry {
    @N.EntryState long bill;

    boolean run(int accountId, boolean $held, boolean flagged) {
        BillRow[] rows;
        /* @normalizer-ir
           rows = from bill as b
               where b.account_id == accountId
               yield { id: b.id }
        */
        long count;
        /* @normalizer-ir
           count = count from rows as row
        */
        bill = count;
        return !$held & !flagged;
    }
}

class Beans {
    static final BillEntry ENTRY = new BillEntry();
    static {
        ENTRY.bill = 0L;
    }
}
