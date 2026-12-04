// review.id is an immutable unique primary key.
import normalizer.intrinsics.N;
class ReviewRow { int id; String status; }
class DueDateService {
    static String firstDueDate(int accountId) {
        ReviewRow[] rows;
        /* @normalizer-ir
           rows = from review as r where r.account_id == accountId
               yield { id: r.id, status: "queued" }
        */
        @N.Nullable ReviewRow selected;
        /* @normalizer-ir
           selected = first from rows as r order by r.id yield r else null
        */
        return selected == null ? "missing" : selected.status;
    }
}
