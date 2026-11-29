interface Quote { int price(int units); }
class ExpressQuote implements Quote {
    public int price(int units) { return units * 2 + 1; }
}
class BulkQuote implements Quote {
    public int price(int units) { return units + 1; }
}
class Calculator {
    static int summarize(boolean express) {
        Quote quote = express ? new ExpressQuote() : new BulkQuote();
        int minimum = quote instanceof ExpressQuote ? 4 : 2;
        return quote.price(minimum);
    }
}
