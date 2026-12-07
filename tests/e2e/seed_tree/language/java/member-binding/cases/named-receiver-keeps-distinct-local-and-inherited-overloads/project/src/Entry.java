class Parent {
    public long price(long items) { return items + 3L; }
}
class Counter extends Parent {
    public int price(int items) { return items + 20; }
}
class Entry {
    static long run(long wholesale, int retail) {
        Counter counter = new Counter();
        long bulkPrice = counter.price(wholesale);
        int retailPrice = counter.price(retail);
        return bulkPrice - retailPrice;
    }
}
