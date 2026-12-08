class Quote { int value; }
interface Store { void calculate(Quote quote); }
class Counter implements Store {
    public void calculate(Quote quote) { quote.value += 5; }
}
class Entry {
    static int run(int quantity) {
        Quote quote = new Quote();
        quote.value = quantity;
        Store counter = new Counter();
        counter.calculate(quote);
        return quote.value;
    }
}
