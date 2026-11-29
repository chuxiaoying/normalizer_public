import normalizer.intrinsics.N;

class StateList {
    @N.EntryState long[] values;

    int update(int offset) {
        return values.length + offset;
    }
}

class Beans {
    static final StateList ENTRY = new StateList();
    static {
        ENTRY.values = new long[2];
    }
}
