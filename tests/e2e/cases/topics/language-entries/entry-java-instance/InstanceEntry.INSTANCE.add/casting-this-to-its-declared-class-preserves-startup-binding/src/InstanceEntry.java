final class Steps {
    int advance(int value) { return value + 1; }
}
class InstanceEntry {
    static final InstanceEntry INSTANCE = new InstanceEntry(new Steps());
    private Steps helper;

    InstanceEntry(Steps configured) {
        ((InstanceEntry) this).helper = configured;
    }

    int add(int value) {
        return helper.advance(value);
    }
}
