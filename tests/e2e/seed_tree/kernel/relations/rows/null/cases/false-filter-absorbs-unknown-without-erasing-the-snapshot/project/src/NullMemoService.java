import normalizer.intrinsics.N;

class BillMemoRow { @N.Nullable String memo; }
class NullMemoService {
    static int missingMemoCount(String label) {
        BillMemoRow[] rows;
        /* @normalizer-ir rows = from bill as b where b.memo != label and false yield { memo: b.memo } */
        int count;
        /* @normalizer-ir count = count from rows as row */
        return count;
    }
}
