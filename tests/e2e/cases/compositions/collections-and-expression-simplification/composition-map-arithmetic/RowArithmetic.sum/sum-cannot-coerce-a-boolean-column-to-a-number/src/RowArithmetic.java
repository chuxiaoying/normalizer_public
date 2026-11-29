class ReviewRow { int id; boolean ready; }
class RowArithmetic {
    static int sum() {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r yield { id: r.id, ready: r.ready } */
        int total;
        /* @normalizer-ir total = sum from rows as r yield r.ready */
        return total;
    }
}
