class Counter { int units; }
class Lease implements AutoCloseable {
    final Counter counter;
    Lease(Counter counter) { this.counter = counter; }
    public void close() { counter.units += 4; }
}
class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();
    int read(boolean priority) {
        Counter counter = new Counter();
        do {
            try (Lease lease = new Lease(counter)) {
                counter.units = 3;
                if (priority) continue;
                counter.units = 8;
            }
        } while (false);
        return counter.units;
    }
}
