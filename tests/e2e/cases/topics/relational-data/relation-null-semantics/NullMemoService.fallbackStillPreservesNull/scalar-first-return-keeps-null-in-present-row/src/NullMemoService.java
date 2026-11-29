import normalizer.intrinsics.N;
class BillMemoRow {
    int id;
    @N.Nullable String memo;
}
class NullMemoService {
    @N.Nullable
    static String fallbackStillPreservesNull(int accountId) {
        BillMemoRow[] bills;
        /* @normalizer-ir
           bills = from bill as b
               where b.account_id == accountId
               yield { id: b.id, memo: b.memo }
        */
        @N.Nullable String value;
        /* @normalizer-ir
           value = first from bills as row
               order by row.id
               yield row.memo else "missing"
        */
        return value;
    }
}
