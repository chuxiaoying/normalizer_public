import normalizer.intrinsics.N;

class BillRow { @N.Nullable String label; }

class Dashboard {
    static final Dashboard INSTANCE = new Dashboard();
    @N.EntryState int displayed;

    void refresh(boolean fetch) {
        int counted = 0;
        if (fetch) {
            BillRow[] rows;
            /* @normalizer-ir rows = from bill as b yield { label: b.label } */
            /* @normalizer-ir counted = count from rows as row yield row.label */
        }
        this.displayed = counted;
    }
}
