// approval.id is an immutable unique primary key.
import normalizer.intrinsics.N;
class ApprovalRow { int id; int amount; }
class PriorityService {
    static int amount() {
        ApprovalRow[] approvals;
        /* @normalizer-ir approvals = from approval as a yield { id: a.id, amount: a.amount } */
        @N.Nullable ApprovalRow first;
        /* @normalizer-ir first = first from approvals as row order by row.id yield { id: row.id, amount: row.amount } else 0 */
        return first == null ? 0 : first.amount;
    }
}
