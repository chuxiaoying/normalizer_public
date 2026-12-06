class SnapshotRow { int accountId; }
class Snapshot {
    static int delta(int accountId) throws java.lang.IllegalArgumentException {
        SnapshotRow[] oldRows;
        /* @normalizer-ir oldRows = from bill as b where b.account_id == accountId yield { accountId: b.account_id } */
        int before;
        /* @normalizer-ir before = count from oldRows as r */
        int written;
        /* @normalizer-ir written = delete from bill as b where b.account_id == accountId returning affected_rows atomic throws IllegalArgumentException */
        SnapshotRow[] newRows;
        /* @normalizer-ir newRows = from bill as b where b.account_id == accountId yield { accountId: b.account_id } */
        int after;
        /* @normalizer-ir after = count from newRows as r */
        return before - after;
    }
}
