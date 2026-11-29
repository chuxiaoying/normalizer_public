final class Step {
    int advance(int value) { return value + 2; }
}
class Counter {
    private static final int FORMAT_VERSION = 1;
    private Step step;
    void setStep(Step configured) { this.step = configured; }
    int add(int value) { return step == null ? value : step.advance(value); }
}
class InstanceEntry {
    static final Step HELPER = new Step();
    static final Counter INSTANCE = new Counter();
    static { INSTANCE.setStep(HELPER); }
}
