final class Step {
    int advance(int value) { return value + 1; }
}
class Service {
    static final Service INSTANCE = new Service(new Step());
    private final Step step;
    Service(Step step) { this.step = step; }
    int read(int value) { return step.advance(value); }
}
class Calculator {
    static int summarize(int value) {
        return Service.INSTANCE.read(value);
    }
}
