class Service {
    static final Service INSTANCE = create();
    private static Service create() { return new Service(); }
    int read(int value) { return value + 1; }
}
class Calculator {
    static int summarize(int value) {
        return Service.INSTANCE.read(value);
    }
}
