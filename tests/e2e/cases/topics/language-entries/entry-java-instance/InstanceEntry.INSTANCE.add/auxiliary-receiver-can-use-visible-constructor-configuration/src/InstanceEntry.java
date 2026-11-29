class Step {
    private final int increment;
    Step(int increment) { this.increment = increment; }
    int advance(int value) { return value + increment; }
}

class Counter {
    private Step step;
    void setStep(Step configured) { this.step = configured; }
    int add(int value) { return step.advance(value); }
}
class InstanceEntry {
    static final Step HELPER = new Step(2);
    static final Counter INSTANCE = new Counter();
    static { INSTANCE.setStep(HELPER); }
}
