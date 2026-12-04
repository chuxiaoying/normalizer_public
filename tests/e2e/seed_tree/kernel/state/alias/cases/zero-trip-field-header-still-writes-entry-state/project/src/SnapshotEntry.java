import normalizer.intrinsics.N;
class Counter { int count; }
class SnapshotEntry {
    @N.EntryState Counter counter;

    int run() {
        Counter current = counter;
        for (current.count = 4; current.count < 3; current.count++) {}
        return current.count;
    }
}
class Beans {
    static final SnapshotEntry ENTRY = new SnapshotEntry();
    static { ENTRY.counter = new Counter(); }
}
