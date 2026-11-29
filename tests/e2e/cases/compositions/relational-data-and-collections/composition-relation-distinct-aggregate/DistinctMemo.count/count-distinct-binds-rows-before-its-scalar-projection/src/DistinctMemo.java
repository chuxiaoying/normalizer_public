import normalizer.intrinsics.N;
class ReviewRow { @N.Nullable String memo; }
class DistinctMemo {
    static int count() {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r yield { memo: r.memo } */
        int count;
        /* @normalizer-ir count = count distinct r.memo from rows as r */
        return count;
    }
}
