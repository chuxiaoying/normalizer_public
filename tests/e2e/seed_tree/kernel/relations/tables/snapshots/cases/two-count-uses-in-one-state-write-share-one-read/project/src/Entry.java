import normalizer.intrinsics.N;
class SnapshotRow { int accountId; }
class Entry {
    static final Entry INSTANCE = new Entry();
    @N.EntryState int total;
    int run(int accountId) {
        SnapshotRow[] rows;
        /* @normalizer-ir rows = from bill as b where b.account_id == accountId yield { accountId: b.account_id } */
        int tally;
        /* @normalizer-ir tally = count from rows as r */
        total = tally * (tally + 1);
        return 1;
    }
}
