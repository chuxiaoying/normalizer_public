class Quote { int total; }
class RetailQuote extends Quote {}
interface Store {
    Quote quote(int quantity);
}
class Counter implements Store {
    public RetailQuote quote(int quantity) {
        RetailQuote bill = new RetailQuote();
        bill.total = quantity + 3;
        return bill;
    }
}
class Entry {
    static int run(int quantity) {
        Store counter = new Counter();
        Quote bill = counter.quote(quantity);
        return bill.total;
    }
}
