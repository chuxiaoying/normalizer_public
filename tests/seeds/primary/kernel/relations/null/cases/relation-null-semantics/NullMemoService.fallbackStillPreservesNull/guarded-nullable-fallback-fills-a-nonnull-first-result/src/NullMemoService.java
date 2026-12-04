import normalizer.intrinsics.N;
class BillMemoRow {
    int id;
    String memo;
}
class NullMemoService {
    static String fallbackStillPreservesNull(int accountId, @N.Nullable String emptyMemo) {
        BillMemoRow[] bills;
        /* @normalizer-ir
           bills = from bill as b
               where b.account_id == accountId
               yield { id: b.id, memo: b.memo }
        */
        if (emptyMemo == null) return "missing";
        String value;
        /* @normalizer-ir
           value = first from bills as row
               order by row.id
               yield row.memo else emptyMemo
        */
        return value;
    }
}
