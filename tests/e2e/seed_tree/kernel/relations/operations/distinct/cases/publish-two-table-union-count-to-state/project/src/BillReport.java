import normalizer.intrinsics.N;
class BillReport {
    static final BillReport INSTANCE = new BillReport();
    @N.EntryState long total;

    int refreshTotal() {
        long count;
        /* @normalizer-ir count = count distinct union pending_bill.account_id: number, posted_bill.account_id: number */
        total = count;
        return 1;
    }
}
