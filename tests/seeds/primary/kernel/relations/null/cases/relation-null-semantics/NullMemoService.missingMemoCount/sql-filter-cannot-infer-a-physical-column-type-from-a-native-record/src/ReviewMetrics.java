record Owner(int id) {}
class ReviewRow { int id; }
class ReviewMetrics {
    static int matchingOwner(Owner owner) {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r where r.owner_id == owner yield { id: r.id } */
        int count;
        /* @normalizer-ir count = count from rows as row */
        return count;
    }
}
