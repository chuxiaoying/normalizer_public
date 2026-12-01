import normalizer.intrinsics.N;

class BillRow { int id; }

class BillEntry {
    @N.EntryState long bill;

    long run(int accountId, int $quota, int total) {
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
        if ($quota == total) return $quota < total ? $quota : total;
        return 7;
    }
}

class Beans {
    static final BillEntry ENTRY = new BillEntry();
    static {
        ENTRY.bill = 0L;
    }
}
