class Counter { int units; }
class Lease {
    final Counter counter;
    Lease(Counter counter) { this.counter = counter; }
    public void close() { counter.units += 3; }
}
class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();
    int read(boolean leased) {
        Counter counter = new Counter();
        counter.units = 3;
        {
            Lease lease = leased ? new Lease(counter) : null;
            try {
                counter.units += 2;
            } finally {
                if (lease != null) lease.close();
            }
        }
        return counter.units;
    }
}
