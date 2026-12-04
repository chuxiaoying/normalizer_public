import normalizer.intrinsics.N;

class FlagRow { int priority; int id; @N.Nullable String memo; @N.Nullable String status; }
class FirstFlag {
    static boolean earliest() {
        FlagRow[] rows;
        /* @normalizer-ir rows = from bill as b yield { priority: b.priority, id: b.id, memo: b.memo, status: b.status } */
        boolean selection;
        /* @normalizer-ir selection = first from rows as row where row.memo != "suppressed" order by row.priority, row.id yield row.memo == "review" else true */
        return selection;
    }
}
