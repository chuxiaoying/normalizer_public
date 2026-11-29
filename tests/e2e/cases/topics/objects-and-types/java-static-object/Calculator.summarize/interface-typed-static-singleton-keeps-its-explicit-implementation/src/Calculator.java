interface Service {
    int read(int value);
}
final class StandardService implements Service {
    public int read(int value) { return value + 1; }
}
class Registry {
    static final Service INSTANCE = new StandardService();
}
class Calculator {
    static int summarize(int value) {
        return Registry.INSTANCE.read(value);
    }
}
