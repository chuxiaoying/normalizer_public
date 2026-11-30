import normalizer.intrinsics.N;

class ByteState {
    @N.EntryState
    byte[] raw;

    static final ByteState INSTANCE = new ByteState();

    int length() {
        return raw.length;
    }
}
