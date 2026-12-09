class Counter { int units; }
class BaseLease {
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
        {
            Lease selected = new Lease(c);
            try { c.units = 2; } finally {
                selected.close();
            }
        }
        return c.units;
    }
}
