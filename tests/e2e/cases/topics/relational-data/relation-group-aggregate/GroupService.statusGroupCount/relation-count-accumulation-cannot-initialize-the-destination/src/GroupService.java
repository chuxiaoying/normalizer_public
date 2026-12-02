class BillGroupRow { String status; int account_id; }
class GroupService { static int statusGroupCount(int accountId) {
BillGroupRow[] bills; /* @normalizer-ir bills = from bill as b where b.account_id == accountId yield { status: b.status, account_id: b.account_id } */
int count; /* @normalizer-ir count += count groups from bills as row by row.status */
return count; } }
