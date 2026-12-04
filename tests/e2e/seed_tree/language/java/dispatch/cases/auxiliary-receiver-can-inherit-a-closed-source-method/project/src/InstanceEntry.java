class StepBase {
    int advance(int value) { return value + 2; }
}
class Step extends StepBase {}

class Counter {
    private Step step;
    void setStep(Step configured) { this.step = configured; }
    int add(int value) { return step.advance(value); }
}
class InstanceEntry {
    static final Step HELPER = new Step();
    static final Counter INSTANCE = new Counter();
    static { INSTANCE.setStep(HELPER); }
}
