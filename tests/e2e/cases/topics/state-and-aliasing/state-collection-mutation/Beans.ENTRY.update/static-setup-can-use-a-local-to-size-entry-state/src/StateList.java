import normalizer.intrinsics.N;

class StateList {
    @N.EntryState int[] values;

    int update(int offset) {
        return values.length + offset;
    }
}

class Beans {
    static final StateList ENTRY = new StateList();
    static {
        int capacity = 2;
        ENTRY.values = new int[capacity];
    }
}
