class Counter {
    int units;
}

class LocalResource implements AutoCloseable {
    private final Counter counter;

    LocalResource(Counter counter) { this.counter = counter; }

    public void close() { counter.units += 3; }
}

class FinallyService {
    static final FinallyService INSTANCE = new FinallyService();

    int read(boolean priority) {
        Counter counter = new Counter();
        try (var lease = new LocalResource(counter)) {
            counter.units = priority ? 5 : 2;
        }
        return counter.units;
    }
}
