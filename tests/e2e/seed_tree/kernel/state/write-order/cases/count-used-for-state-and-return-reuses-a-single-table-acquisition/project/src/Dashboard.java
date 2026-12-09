import normalizer.intrinsics.N;

class BillRow { @N.Nullable String label; }

class Dashboard {
    static final Dashboard INSTANCE = new Dashboard();
    @N.EntryState int displayed;

    int refresh() {
        BillRow[] rows;
        /* @normalizer-ir rows = from bill as b yield { label: b.label } */
        int counted;
        /* @normalizer-ir counted = count from rows as row yield row.label */
        store(counted);
        return counted;
    }
    void store(int count) { this.displayed = count; }
}
