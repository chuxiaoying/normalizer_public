import normalizer.intrinsics.N;

class Entry {
    static final Entry INSTANCE = new Entry();
    @N.EntryState int value;

    int read(Object value) {
        return this.value;
    }
}
