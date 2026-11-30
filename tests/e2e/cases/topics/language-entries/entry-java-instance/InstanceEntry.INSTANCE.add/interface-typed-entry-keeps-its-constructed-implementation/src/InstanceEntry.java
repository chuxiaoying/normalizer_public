interface Step {
    int add(int value);
}
final class StandardStep implements Step {
    public int add(int value) { return value + 2; }
}
class InstanceEntry {
    static final Step INSTANCE = new StandardStep();
}
