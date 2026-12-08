import normalizer.intrinsics.N;

class BillRow { @N.Nullable String label; }

class Dashboard {
    static final Dashboard INSTANCE = new Dashboard();
    @N.EntryState int displayed;

    void refresh(boolean publish) {
        BillRow[] rows;
        /* @normalizer-ir rows = from bill as b yield { label: b.label } */
        int counted;
        /* @normalizer-ir counted = count from rows as row yield row.label */
        if (publish) this.displayed = counted;
    }
}
