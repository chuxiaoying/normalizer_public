// queue.id is an immutable unique primary key.
import normalizer.intrinsics.N;
class QueueRow { int id; }
class DueDateService {
    static int firstDueDate() {
        QueueRow[] rows;
        /* @normalizer-ir rows = from queue as r yield { id: r.id } */
        @N.Nullable QueueRow selected;
        /* @normalizer-ir selected = first from rows as r order by r.id yield r else null */
        int count;
        /* @normalizer-ir count = count from [0,N.length(selected)) */
        return count;
    }
}
