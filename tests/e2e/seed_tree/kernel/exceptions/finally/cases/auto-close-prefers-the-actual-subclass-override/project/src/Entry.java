class Counter { int units; }
class BaseLease implements AutoCloseable {
    final Counter c;
    BaseLease(Counter c) { this.c = c; }
    public void close() { c.units += 5; }
}
final class Lease extends BaseLease {
    Lease(Counter c) { super(c); }
    public void close() { c.units += 9; }
}
final class Entry {
    static int run() {
        Counter c = new Counter();
        try (Lease selected = new Lease(c)) { c.units = 2; }
        return c.units;
    }
}
