class ReviewRow {
    boolean label;
    boolean approved;
}

class Review {
    static int count(boolean enabled) {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r
           yield { label: r.status, approved: r.status } */
        int count;
        /* @normalizer-ir count = count from rows as r
           where r.label == enabled and r.approved == enabled */
        return count;
    }
}
