// review.id is an immutable unique primary key; priority can tie.
import normalizer.intrinsics.N;
class ReviewRow { int id; int priority; int amount; }
class DueDateService {
    static int firstDueDate(boolean byId, int fallback) {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r yield { id: r.id, priority: r.priority, amount: r.amount } */
        @N.Nullable ReviewRow firstPriority;
        /* @normalizer-ir firstPriority = first from rows as r order by r.priority, r.id yield r else null */
        if (firstPriority == null) return fallback;
        @N.Nullable ReviewRow firstId;
        /* @normalizer-ir firstId = first from rows as r order by r.id yield r else null */
        if (firstId == null) return fallback;
        ReviewRow chosen = firstPriority;
        if (byId) chosen = firstId;
        return chosen.amount;
    }
}
