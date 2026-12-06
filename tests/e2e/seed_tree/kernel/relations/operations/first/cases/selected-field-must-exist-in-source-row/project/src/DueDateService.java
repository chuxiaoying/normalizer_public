// review.id is an immutable unique primary key.
import normalizer.intrinsics.N;
class ReviewRow { int id; int amount; }
class LocalizedReview { int id; int amount; String title; }
class DueDateService {
    static int firstDueDate() {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r yield { id: r.id, amount: r.amount } */
        @N.Nullable LocalizedReview selected;
        /* @normalizer-ir selected = first from rows as r order by r.id yield r else null */
        return selected == null ? 0 : (selected.title == null ? 1 : 2);
    }
}
