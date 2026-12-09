import normalizer.intrinsics.N;
class DbFailure extends RuntimeException {}
class BillRow { @N.Nullable String label; }

class BillReport {
    static int settle(int[] options) {
        BillRow[] rows;
        /* @normalizer-ir rows = from bill as b yield {label: b.label} */
        int count;
        /* @normalizer-ir count = count from rows as r yield r.label */
        int selected;
        /* @normalizer-ir selected = choose from options else count */
        int removed;
        /* @normalizer-ir removed = delete from bill as b where b.label == "obsolete"
               returning affected_rows atomic throws DbFailure */
        return selected;
    }
}
