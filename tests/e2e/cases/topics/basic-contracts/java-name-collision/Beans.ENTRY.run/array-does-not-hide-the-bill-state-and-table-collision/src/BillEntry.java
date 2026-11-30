import normalizer.intrinsics.N;

class BillRow { @N.Nullable String label; }

class BillEntry {
    @N.EntryState int bill;
    static int labelCount() {
        BillRow[] rows;
        /* @normalizer-ir rows = from bill as b yield { label: b.label } */
        int counted;
        /* @normalizer-ir counted = count from rows as r yield r.label */
        return counted;
    }
    int run(int[] bill) {
        int backup = BillEntry.labelCount();
        int selected;
        /* @normalizer-ir selected = choose from bill else backup */
        return this.bill + selected;
    }
}

class Beans {
    static final BillEntry ENTRY = new BillEntry();
    static { ENTRY.bill = 0; }
}
