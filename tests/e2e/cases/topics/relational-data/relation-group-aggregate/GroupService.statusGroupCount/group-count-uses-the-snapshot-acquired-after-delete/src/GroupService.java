class DbFailure extends RuntimeException {}
class BillGroupRow {
    String status;
    int account_id;
}
class GroupService {
    static int statusGroupCount(int accountId) throws DbFailure {
        int written;
        /* @normalizer-ir written = delete from bill as row where row.account_id == accountId returning affected_rows atomic throws DbFailure */
        BillGroupRow[] bills;
        /* @normalizer-ir
           bills = from bill as row yield { status: row.status, account_id: row.account_id }
        */
        int count;
        /* @normalizer-ir
           count = count groups from bills as b by b.status
        */
        return count;
    }
}
