import normalizer.intrinsics.N;

class Captions {}

class Counter {
    @N.EntryState
    int value;

    int read() {
        Captions captions;
        /* @normalizer-ir captions = value.map_empty(text, text?) */
        this.value = captions == null ? 0 : 1;
        return this.value;
    }
}

class Beans {
    static final Counter ENTRY = new Counter();
}
