import normalizer.intrinsics.N;
class Counter {
    @N.EntryState int count;
    @N.EntryState int stage;

    int incrementIfRequested(boolean enabled) {
        try {
            if (!enabled) throw new IllegalArgumentException();
            count = 5;
            stage = 9;
            count = 5;
        } catch (IllegalArgumentException disabled) {
            return 0;
        }
        return count;
    }
}
class Beans {
    static final Counter ENTRY = new Counter();
}
