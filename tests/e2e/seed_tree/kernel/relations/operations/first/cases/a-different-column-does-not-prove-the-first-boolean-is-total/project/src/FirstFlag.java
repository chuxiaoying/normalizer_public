// 数据源约束：bill.id 是非空唯一主键。
import normalizer.intrinsics.N;
class FlagRow { int priority; int id; @N.Nullable String memo; @N.Nullable String audit; }
class FirstFlag {
    static boolean earliest() {
        FlagRow[] rows;
        /* @normalizer-ir rows = from bill as b yield { priority: b.priority, id: b.id, memo: b.memo, audit: b.audit } */
        boolean selection;
        /* @normalizer-ir selection = first from rows as row where row.audit is not null order by row.priority, row.id yield row.memo == "go" else true */
        return selection;
    }
}
