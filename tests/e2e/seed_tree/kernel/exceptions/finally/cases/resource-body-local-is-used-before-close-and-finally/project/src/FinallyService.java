class Counter { int units; }
class Lease {
    final Counter counter;
    Lease(Counter counter) { this.counter = counter; }
    public void close() { counter.units += 3; }
}
class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();
    int read(boolean priority) {
        Counter counter = new Counter();
        try {
            Lease lease = new Lease(counter);
            try {
                int batch = priority ? 5 : 2;
                counter.units = batch * 2;
            } finally {
                lease.close();
            }
        } finally {
            counter.units *= 2;
        }
        return counter.units;
    }
}
