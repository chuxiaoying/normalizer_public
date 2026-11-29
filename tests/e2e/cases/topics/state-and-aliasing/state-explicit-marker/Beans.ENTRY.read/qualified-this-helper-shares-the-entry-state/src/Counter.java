import normalizer.intrinsics.N;

class Counter {
    @N.EntryState
    int value;

    int read() {
        return this.increment(3);
    }

    int increment(int delta) {
        return this.value + delta;
    }
}

class Beans {
    static final Counter ENTRY = new Counter();
}
