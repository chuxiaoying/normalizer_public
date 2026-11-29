import normalizer.intrinsics.N;

class Counter {
    @N.EntryState double value;

    Counter(double start) {
        this.value = start;
    }

    double read() {
        return this.value;
    }
}

class Beans {
    static final Counter ENTRY = new Counter(7L);
}
