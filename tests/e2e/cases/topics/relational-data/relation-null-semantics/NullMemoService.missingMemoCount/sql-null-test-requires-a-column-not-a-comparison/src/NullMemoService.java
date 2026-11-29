import normalizer.intrinsics.N;
class NoticeRow { @N.Nullable String memo; }
class NullMemoService {
    static int missingMemoCount() {
        NoticeRow[] rows;
        /* @normalizer-ir rows = from notice as n yield { memo: n.memo } */
        int total;
        /* @normalizer-ir total = count from rows as r where (r.memo == "urgent") IS NULL */
        return total;
    }
}
