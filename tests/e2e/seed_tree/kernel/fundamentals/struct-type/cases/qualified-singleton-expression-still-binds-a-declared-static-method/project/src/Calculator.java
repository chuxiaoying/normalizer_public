class Service {
    static final Service INSTANCE = new Service();
    static int increment(int value) { return value + 1; }
}
class Calculator {
    static int summarize(int value) {
        return Service.INSTANCE.increment(value);
    }
}
