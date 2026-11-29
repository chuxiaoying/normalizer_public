class ReviewRow { int amount; }
class ReduceValues {
    static int sumFrom(int minimum) {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r yield { amount: r.amount } */
        int total;
        /* @normalizer-ir total = sum from rows as r yield r.amount where r.amount > minimum */
        return total;
    }
}
