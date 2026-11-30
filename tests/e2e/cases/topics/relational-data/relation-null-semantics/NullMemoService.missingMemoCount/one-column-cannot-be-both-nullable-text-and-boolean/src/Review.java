import normalizer.intrinsics.N;

class ReviewRow {
    @N.Nullable String label;
    boolean approved;
}

class Review {
    static int count() {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r
           yield { label: r.status, approved: r.status } */
        int count;
        /* @normalizer-ir count = count from rows as r */
        return count;
    }
}
