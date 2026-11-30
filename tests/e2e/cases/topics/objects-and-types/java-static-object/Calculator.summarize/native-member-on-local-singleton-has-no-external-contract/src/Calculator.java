class Service {
    static final Service INSTANCE = new Service();
    native int read(int value);
}
class Calculator {
    static int summarize(int value) {
        return Service.INSTANCE.read(value);
    }
}
