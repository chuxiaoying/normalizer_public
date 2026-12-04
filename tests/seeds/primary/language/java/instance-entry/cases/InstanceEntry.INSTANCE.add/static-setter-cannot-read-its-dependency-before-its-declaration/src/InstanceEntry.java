class Step {
    int advance(int value) { return value + 1; }
}
class Counter {
    private Step step;
    void setStep(Step configured) { this.step = configured; }
    int add(int offset) { return step.advance(offset); }
}
class InstanceEntry {
    static final Counter INSTANCE = new Counter();
    static { INSTANCE.setStep(HELPER); }
    static final Step HELPER = new Step();
}
