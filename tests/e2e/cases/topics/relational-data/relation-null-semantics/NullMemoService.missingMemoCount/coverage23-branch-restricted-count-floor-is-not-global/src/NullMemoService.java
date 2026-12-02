import normalizer.intrinsics.N;

class BillMemoRow {
    int accountId;
    @N.Nullable String memo;
}
class NullMemoService {
    static int missingMemoCount(int accountId, boolean include) {
        int count = -3;
        if (include) {
            BillMemoRow[] bills;
            /* @normalizer-ir
               bills = from bill as b
                   where b.account_id == accountId
                   yield { accountId: b.account_id, memo: b.memo }
            */
            /* @normalizer-ir
               count = count from bills as row where row.memo IS NULL
            */
        }
        return count < 0 ? 701 : 703;
    }
}
