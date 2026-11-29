import normalizer.intrinsics.N;

class MemoSlot {
    int id;
    int priority;
    @N.Nullable String memo;
}

class OrderedMemo {
    static int atOffset(boolean paused, int accountId, int target) {
        boolean include = !paused && target == accountId + 7;
        MemoSlot[] rows;
        /* @normalizer-ir
           rows = from bill as b
               where include
               order by b.priority, b.id
               yield { id: b.id, priority: b.priority, memo: b.memo }
        */
        return rows.length;
    }
}
