interface Step {
    int advance(int value);
}
final class DefaultStep implements Step {
    public int advance(int value) { return value + 1; }
}
final class ConfiguredStep implements Step {
    public int advance(int value) { return value + 2; }
}
class InstanceEntry {
    static final InstanceEntry INSTANCE = new InstanceEntry(new DefaultStep(), new ConfiguredStep());
    private Step step;

    InstanceEntry(Step defaultStep, Step configuredStep) {
        this.step = defaultStep;
        this.step = configuredStep;
    }

    int add(int value) {
        return step.advance(value);
    }
}
