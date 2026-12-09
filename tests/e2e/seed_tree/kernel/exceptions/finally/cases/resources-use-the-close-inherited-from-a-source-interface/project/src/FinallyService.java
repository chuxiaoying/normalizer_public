class Counter { int units; }
interface ClosingLease {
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
        {
            ClosingLease lease = new LocalResource(counter);
            try {
                counter.units = priority ? 5 : 2;
            } finally {
                lease.close();
            }
        }
        return counter.units;
    }
}
