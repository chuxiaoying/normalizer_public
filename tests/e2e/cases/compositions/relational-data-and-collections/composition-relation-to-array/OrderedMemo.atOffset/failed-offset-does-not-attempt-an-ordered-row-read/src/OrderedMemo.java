import normalizer.intrinsics.N;

class MemoSlot {
    int id;
    int priority;
    @N.Nullable String memo;
}

class OrderedMemo {
    static int unavailableOffset() { throw new IllegalArgumentException(); }

    @N.Nullable
    static String atOffset(int accountId, boolean missingOffset) {
        MemoSlot[] rows;
        /* @normalizer-ir
           rows = from bill as b
               where b.account_id == accountId
               order by b.priority, b.id
               yield { id: b.id, priority: b.priority, memo: b.memo }
        */
        if (missingOffset) return rows[unavailableOffset()].memo;
        return rows[1].memo;
    }
}
