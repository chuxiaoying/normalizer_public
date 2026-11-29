class Counter { int units; }
interface ClosingLease extends AutoCloseable {
    void release(int fee);
    default void close() { release(3); }
}
class LocalResource implements ClosingLease {
    private final Counter counter;
    LocalResource(Counter counter) { this.counter = counter; }
    public void release(int fee) { counter.units += fee; }
}
class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();
    int read(boolean priority) {
        Counter counter = new Counter();
        try (LocalResource lease = new LocalResource(counter)) {
            counter.units = priority ? 5 : 2;
        }
        return counter.units;
    }
}
