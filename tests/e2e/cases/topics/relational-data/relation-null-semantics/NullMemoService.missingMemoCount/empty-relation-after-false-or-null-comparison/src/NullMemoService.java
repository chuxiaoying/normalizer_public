import normalizer.intrinsics.N;

class BillMemoRow { @N.Nullable String memo; }
class NullMemoService {
    static int missingMemoCount(String label) {
        BillMemoRow[] rows;
        /* @normalizer-ir rows = from bill as b where false and (b.memo != label or b.memo == label) yield { memo: b.memo } */
        int count;
        /* @normalizer-ir count = count from rows as row */
        return count;
    }
}
