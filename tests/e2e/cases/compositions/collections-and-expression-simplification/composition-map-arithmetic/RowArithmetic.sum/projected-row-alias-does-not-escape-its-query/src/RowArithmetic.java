class ReviewRow { int id; int amount; }
class ReviewAmount { int amount; }
class RowArithmetic {
    static int sum() {
        ReviewRow[] original;
        /* @normalizer-ir original = from review as previous yield { id: previous.id, amount: previous.amount } */
        ReviewAmount[] selected;
        /* @normalizer-ir selected = from original as current yield { amount: previous.amount } */
        int sum;
        /* @normalizer-ir sum = sum from selected as s yield s.amount */
        return sum;
    }
}
