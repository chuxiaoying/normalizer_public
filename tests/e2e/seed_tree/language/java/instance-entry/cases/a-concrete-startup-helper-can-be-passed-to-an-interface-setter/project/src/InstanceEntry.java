interface Step { int advance(int value); }
final class StandardStep implements Step {
    public int advance(int value) { return value + 2; }
}
class Counter {
    private Step step;
    void setStep(Step configured) { this.step = configured; }
    int add(int value) { return step.advance(value); }
}
class InstanceEntry {
    static final StandardStep HELPER = new StandardStep();
    static final Counter INSTANCE = new Counter();
    static { INSTANCE.setStep(HELPER); }
}
