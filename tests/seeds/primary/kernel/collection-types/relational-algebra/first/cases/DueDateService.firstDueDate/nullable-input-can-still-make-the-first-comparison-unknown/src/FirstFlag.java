// 数据源约束：bill.id 是非空唯一主键。
import normalizer.intrinsics.N;
class FlagRow { int priority; int id; String memo; }
class FirstFlag {
    static boolean earliest(@N.Nullable String target) {
        FlagRow[] rows;
        /* @normalizer-ir rows = from bill as b yield { priority: b.priority, id: b.id, memo: b.memo } */
        boolean selection;
        /* @normalizer-ir selection = first from rows as row order by row.priority, row.id yield row.memo == target else true */
        return selection;
    }
}
