class Counter { int units; }
class Lease implements AutoCloseable {
    final Counter counter;
    Lease(Counter counter) { this.counter = counter; }
    public void close() { counter.units += 3; }
}
class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();
    int read(boolean leased) {
        Counter counter = new Counter();
        counter.units = 3;
        try (Lease lease = leased ? new Lease(counter) : null) {
            counter.units += 2;
        }
        return counter.units;
    }
}
