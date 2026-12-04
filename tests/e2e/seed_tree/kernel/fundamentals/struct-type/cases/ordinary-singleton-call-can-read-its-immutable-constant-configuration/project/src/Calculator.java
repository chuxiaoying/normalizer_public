class Service {
    static final Service INSTANCE = new Service();
    private final int increment = 2;

    int read(int value) {
        return value + increment;
    }
}
class Calculator {
    static int summarize(int value) {
        return Service.INSTANCE.read(value);
    }
}
