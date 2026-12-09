class Counter { int units; }
final class Lease {
    final Counter counter;
    final int amount;
    Lease(Counter counter, int amount) { this.counter = counter; this.amount = amount; }
    public void close() { counter.units += amount; }
}
final class Entry {
    static int run(boolean priority) {
        Counter counter = new Counter();
        {
            var selected = priority ? new Lease(counter, 7) : new Lease(counter, 3);
            try {
                counter.units = 2;
            } finally {
                selected.close();
            }
        }
        return counter.units;
    }
}
