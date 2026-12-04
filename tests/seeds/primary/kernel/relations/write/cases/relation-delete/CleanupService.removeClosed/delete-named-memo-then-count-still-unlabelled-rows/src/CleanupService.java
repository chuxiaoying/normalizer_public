import normalizer.intrinsics.N;

class DbFailure extends RuntimeException {}
class MemoRow { int accountId; @N.Nullable String memo; }

class CleanupService {
    static int removeClosed(int accountId, String memo) throws DbFailure {
        int removed;
        /* @normalizer-ir
           removed = delete from memo_log as m
               where m.memo == memo and m.account_id == accountId
               returning affected_rows atomic throws DbFailure
        */
        MemoRow[] remaining;
        /* @normalizer-ir
           remaining = from memo_log as m
               where m.account_id == accountId
               yield {accountId: m.account_id, memo: m.memo}
        */
        int unlabelled;
        /* @normalizer-ir unlabelled = count from remaining as r where r.memo IS NULL */
        return unlabelled;
    }
}
