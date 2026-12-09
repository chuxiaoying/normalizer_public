class Counter { int units; }
class Lease {
    final Counter counter;
    Lease(Counter counter) { this.counter = counter; }
    public void close() { counter.units += 4; }
}
class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();
    int read(boolean priority) {
        Counter counter = new Counter();
        do {
            {
                Lease lease = new Lease(counter);
                try {
                    counter.units = 3;
                    if (priority) continue;
                    counter.units = 8;
                } finally {
                    lease.close();
                }
            }
        } while (false);
        return counter.units;
    }
}
