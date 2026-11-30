class ReviewRow { int amount; }
class ReviewTotals {
    static int underBothCaps(int quotedCap, int policyCap) {
        ReviewRow[] rows;
        /* @normalizer-ir rows = from review as r yield { amount: r.amount } */
        int total;
        /* @normalizer-ir total = sum from rows as r where r.amount <= min(quotedCap, policyCap) yield r.amount */
        return total;
    }
}
