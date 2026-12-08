class Parent {
    public long price(long items) { return items + 3L; }
}
class Counter extends Parent {
    public int price(int items) { return items + 20; }
}
class Entry {
    static long run(long items) { return new Counter().price(items); }
}
