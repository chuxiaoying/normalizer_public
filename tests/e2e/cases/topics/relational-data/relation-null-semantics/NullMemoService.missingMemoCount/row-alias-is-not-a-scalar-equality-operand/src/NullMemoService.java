class ReviewRow { int id; int amount; }
class NullMemoService {
    static int missingMemoCount() {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r yield { id: r.id, amount: r.amount } */
        int count;
        /* @normalizer-ir count = count from rows as r where r == r */
        return count;
    }
}
