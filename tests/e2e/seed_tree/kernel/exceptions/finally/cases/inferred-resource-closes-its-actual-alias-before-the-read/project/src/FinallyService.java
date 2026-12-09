class Counter {
    int units;
}

class LocalResource {
    private final Counter counter;

    LocalResource(Counter counter) { this.counter = counter; }

    public void close() { counter.units += 3; }
}

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean priority) {
        Counter counter = new Counter();
        {
            var lease = new LocalResource(counter);
            try {
                counter.units = priority ? 5 : 2;
            } finally {
                lease.close();
            }
        }
        return counter.units;
    }
}
