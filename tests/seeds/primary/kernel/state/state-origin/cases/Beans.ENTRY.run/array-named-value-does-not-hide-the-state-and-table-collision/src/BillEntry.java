import normalizer.intrinsics.N;

class BillRow { @N.Nullable String label; }

class BillEntry {
    @N.EntryState int value;
    static int labelCount() {
        BillRow[] rows;
        /* @normalizer-ir rows = from value as b yield { label: b.label } */
        int counted;
        /* @normalizer-ir counted = count from rows as r yield r.label */
        return counted;
    }
    int run(int[] value) {
        int backup = BillEntry.labelCount();
        int selected;
        /* @normalizer-ir selected = choose from value else backup */
        return this.value + selected;
    }
}

class Beans {
    static final BillEntry ENTRY = new BillEntry();
    static { ENTRY.value = 0; }
}
