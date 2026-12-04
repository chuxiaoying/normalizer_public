final class Step<Item> {
    int advance(int value) { return value + 1; }
}
class InstanceEntry {
    static final InstanceEntry INSTANCE = new InstanceEntry(new Step<String>());
    private final Step<String> step;

    InstanceEntry(Step<String> step) { this.step = step; }
    int add(int value) { return step.advance(value); }
}
