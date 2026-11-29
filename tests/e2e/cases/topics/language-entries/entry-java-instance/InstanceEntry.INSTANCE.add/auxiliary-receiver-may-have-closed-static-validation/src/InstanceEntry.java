class Step {
    static {
        int minimum = 0;
        int maximum = 100;
        if (minimum > maximum) throw new IllegalStateException();
    }
    int advance(int value) { return value + 2; }
}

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
