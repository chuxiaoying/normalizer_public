class Service {
    static final Service INSTANCE = new Service();
    int read(int value) { return value + 1; }
    long read(long value) { return value + 100; }
}
class Calculator {
    static int summarize(int value) {
        return Service.INSTANCE.read(value);
    }
}
