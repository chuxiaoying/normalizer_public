class Quote {
    int amount;
    int id;
}

class QuoteChoice {
    static int choose(Quote left, Quote right) {
        return left.amount <= right.amount ? left.id : right.id;
    }
}
