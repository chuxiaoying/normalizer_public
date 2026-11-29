import normalizer.intrinsics.N;

class MemoSlot {
    int id;
    int priority;
    @N.Nullable String memo;
}
class StaleCursor extends RuntimeException {}

class OrderedMemo {
    static int revalidateStaleCursor() { throw new StaleCursor(); }

    static boolean atOffset(int accountId, boolean staleCursor) {
        MemoSlot[] rows;
        /* @normalizer-ir
           rows = from bill as b
               where b.account_id == accountId
               order by b.priority, b.id
               yield { id: b.id, priority: b.priority, memo: b.memo }
        */
        if (staleCursor) {
            try {
                return rows[revalidateStaleCursor()] != null;
            } catch (StaleCursor ignored) {
                return false;
            }
        }
        return rows[1] != null;
    }
}
