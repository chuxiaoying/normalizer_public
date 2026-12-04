import normalizer.intrinsics.N;
class MemoRow { @N.Nullable String memo; }
class NullMemoService {
    static int missingMemoCount(boolean usePosted) {
        MemoRow[] selected;
        /* @normalizer-ir selected = from pending_bill as p yield { memo: p.memo } */
        if (usePosted) {
            /* @normalizer-ir selected = from posted_bill as q yield { memo: q.memo } */
        }
        int missing;
        /* @normalizer-ir missing = count from selected as r where r.memo IS NULL */
        return missing;
    }
}
