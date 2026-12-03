class ReviewRow {
    int id;
    String label;
    boolean approved;
}

class Review {
    static int count() {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r
           yield { id: r.id, label: "ready", approved: true } */
        int count;
        /* @normalizer-ir count = count from rows as r where r.label == r.approved */
        return count;
    }
}
