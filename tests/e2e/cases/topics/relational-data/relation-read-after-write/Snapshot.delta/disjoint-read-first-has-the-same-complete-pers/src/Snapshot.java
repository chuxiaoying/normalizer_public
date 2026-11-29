class DbFailure extends RuntimeException {}
class SnapshotRow { int accountId; }
class Snapshot {
    static int delta(int accountId, boolean enabled) throws DbFailure {
        if (!enabled) {
            SnapshotRow[] rows;
            /* @normalizer-ir rows = from bill as b where b.account_id == accountId yield { accountId: b.account_id } */
            int total;
            /* @normalizer-ir total = count from rows as row */
            return total;
        }
        {
            int written;
            /* @normalizer-ir written = delete from bill as b where b.account_id == accountId returning affected_rows atomic throws DbFailure */
            return 0;
        }
    }
}
