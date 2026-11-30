import normalizer.intrinsics.N;

class BillRow { int id; }

class BillEntry {
    @N.EntryState long bill;

    long run(int accountId) {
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
        return bill + count;
    }
}

class Beans {
    static final BillEntry ENTRY = new BillEntry();
    static {
        ENTRY.bill = 0L;
    }
}
