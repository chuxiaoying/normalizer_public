record Owner(String code) {}
class ReviewRow { int id; }
class DistinctMemo {
    static int count(Owner owner) {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r yield { id: r.id } */
        int total;
        /* @normalizer-ir total = count from rows as r yield owner */
        return total;
    }
}
