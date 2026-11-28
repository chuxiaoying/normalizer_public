import normalizer.intrinsics.N;

class MemoSlot {
    int id;
    int priority;
    @N.Nullable String memo;
}

class OrderedMemo {
    @N.Nullable
    static String atOffset(int accountId, int offset) {
        MemoSlot[] rows;
        /* @normalizer-ir
           rows = from bill as b
               where b.account_id == accountId
               order by b.priority, b.id
               yield { id: b.id, priority: b.priority, memo: b.memo }
        */
        final int count = rows.length;
        if (offset >= count || offset < 0) return "missing";
        return rows[offset].memo;
    }
}
