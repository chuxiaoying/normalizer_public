class Parent {
    public int price(int count, long units) { return 3; }
}
class Counter extends Parent {
    public int price(long count, int units) { return 20; }
}
class Entry {
    static int run(short count, short units) { return new Counter().price(count, units); }
}
