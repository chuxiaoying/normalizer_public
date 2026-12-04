class Step {
    int increment;
    int advance(int value) { return value + increment; }
}
class Counter {
    private Step step;
    void setStep(Step configured) { this.step = configured; }
    int add(int value) { return step.advance(value); }
}
class InstanceEntry {
    static final Step HELPER = new Step();
    static final Counter INSTANCE = new Counter();
    static {
        HELPER.increment = 2;
        INSTANCE.setStep(HELPER);
    }
}
