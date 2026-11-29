import normalizer.intrinsics.N;
final class Steps {
    int advance(int value) { return value + 1; }
}
class InstanceEntry {
    static final InstanceEntry INSTANCE = new InstanceEntry(new Steps());
    @N.Nullable private final Steps step;

    InstanceEntry(Steps step) { this.step = step; }

    int add(int value) {
        return step == null ? value : step.advance(value);
    }
}
