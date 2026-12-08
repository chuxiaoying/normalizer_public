class Parent {
    public long price(int units) { return units + 3L; }
}
class Counter extends Parent {
    public long price(long units) { return units + 20L; }
}
class Entry {
    static long run(short units) { return new Counter().price(units); }
}
