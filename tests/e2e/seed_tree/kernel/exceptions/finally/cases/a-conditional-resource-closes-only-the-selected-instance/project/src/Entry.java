class Counter { int units; }
final class Lease implements AutoCloseable {
    final Counter counter;
    final int amount;
    Lease(Counter counter, int amount) { this.counter = counter; this.amount = amount; }
    public void close() { counter.units += amount; }
}
final class Entry {
    static int run(boolean priority) {
        Counter counter = new Counter();
        try (var selected = priority ? new Lease(counter, 7) : new Lease(counter, 3)) {
            counter.units = 2;
        }
        return counter.units;
    }
}
