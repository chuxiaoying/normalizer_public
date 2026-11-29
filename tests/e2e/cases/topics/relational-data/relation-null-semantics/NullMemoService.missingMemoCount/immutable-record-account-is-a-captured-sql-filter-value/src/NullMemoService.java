import normalizer.intrinsics.N;

record MemoRequest(int accountId) {}
class MemoRow { int accountId; @N.Nullable String memo; }

class NullMemoService {
    static int missingMemoCount(MemoRequest request) {
        MemoRow[] rows;
        /* @normalizer-ir rows = from bill as b
           where b.account_id == request.accountId
           yield { accountId: b.account_id, memo: b.memo } */
        int count;
        /* @normalizer-ir count = count from rows as r where r.memo IS NULL */
        return count;
    }
}
