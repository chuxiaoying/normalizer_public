import normalizer.intrinsics.N;
class NoticeRow { int id; }
class NullMemoService {
    static int missingMemoCount(@N.Nullable String requestedMemo) {
        NoticeRow[] rows;
        /* @normalizer-ir rows = from notice as r yield { id: r.id } */
        int count;
        /* @normalizer-ir count = count from rows as r where requestedMemo IS NULL */
        return count;
    }
}
