import normalizer.intrinsics.N;
class BillGroupRow {
    String status;
    int account_id;
}
class GroupService {
    static int statusGroupCount() {
        BillGroupRow[] bills;
        /* @normalizer-ir
           bills = from bill as row yield { status: row.status, account_id: row.account_id }
        */
        int count;
        /* @normalizer-ir
           count = count groups from bills as b by b.status, N.max(b.account_id, 0)
        */
        return count;
    }
}
