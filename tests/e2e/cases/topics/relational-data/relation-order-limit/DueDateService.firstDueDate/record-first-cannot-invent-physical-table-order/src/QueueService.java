// queue.id is an immutable unique primary key; physical table rows have no inherent order.
import normalizer.intrinsics.N;
class QueueRow { int id; int amount; }
class QueueService {
    static int nextAmount() {
        QueueRow[] rows;
        /* @normalizer-ir rows = from queue as r yield { id: r.id, amount: r.amount } */
        @N.Nullable QueueRow out;
        /* @normalizer-ir out = first from rows as r yield r else null */
        return out == null ? 0 : out.amount;
    }
}
