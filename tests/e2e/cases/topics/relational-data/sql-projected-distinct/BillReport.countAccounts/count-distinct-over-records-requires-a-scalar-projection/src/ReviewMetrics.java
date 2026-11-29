class ReviewRow { int account; int rating; }
class ReviewMetrics {
    static int activeAccounts() {
        ReviewRow[] reviews;
        /* @normalizer-ir reviews = from review as r yield { account: r.account_id, rating: r.rating } */
        int total;
        /* @normalizer-ir total = count distinct from reviews as row where row.rating > 0 */
        return total;
    }
}
