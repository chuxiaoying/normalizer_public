import normalizer.intrinsics.N;

class Catalog { native String note(); }

class ReceiptPick {
    static final ReceiptPick INSTANCE = new ReceiptPick(new Catalog());
    @N.External private final Catalog catalog;

    ReceiptPick(Catalog catalog) { this.catalog = catalog; }

    int choose(int[] values, int backup) {
        catalog.note();
        int pick;
        /* @normalizer-ir pick = choose from values else backup */
        return pick;
    }
}
