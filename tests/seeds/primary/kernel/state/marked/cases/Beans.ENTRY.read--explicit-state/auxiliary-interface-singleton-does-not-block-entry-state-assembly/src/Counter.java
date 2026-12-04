import normalizer.intrinsics.N;
interface Labeler {
    int label(int value);
}
final class StandardLabeler implements Labeler {
    public int label(int value) { return value + 1; }
}
class Counter {
    @N.EntryState int value;

    int read(int offset) {
        return this.value + offset;
    }
}
class Beans {
    static final Labeler LABELER = new StandardLabeler();
    static final Counter ENTRY = new Counter();

    static {
        ENTRY.value = 7;
    }
}
