class ReviewRow { int id; int priority; }
class ReviewLayout {
    static int count() {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r yield { id: r.id, rank: r.priority } */
        int n;
        /* @normalizer-ir n = count from rows as row */
        return n;
    }
}
