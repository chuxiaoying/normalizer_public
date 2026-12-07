class Quote { int total; }
interface Store {
    Quote quote(int quantity);
}
class Counter implements Store {
    public Quote quote(int quantity) {
        Quote bill = new Quote();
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
