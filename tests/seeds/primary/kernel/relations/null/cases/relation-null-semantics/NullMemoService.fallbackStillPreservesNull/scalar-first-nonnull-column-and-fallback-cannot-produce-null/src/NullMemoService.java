import normalizer.intrinsics.N;
class BillMemoRow {
    int id;
    String memo;
}
class NullMemoService {
    static boolean fallbackStillPreservesNull(int accountId) {
        BillMemoRow[] bills;
        /* @normalizer-ir
           bills = from bill as b
               where b.account_id == accountId
               yield { id: b.id, memo: b.memo }
        */
        String value;
        /* @normalizer-ir
           value = first from bills as row
               order by row.id
               yield row.memo else "missing"
        */
        return value == null;
    }
}
