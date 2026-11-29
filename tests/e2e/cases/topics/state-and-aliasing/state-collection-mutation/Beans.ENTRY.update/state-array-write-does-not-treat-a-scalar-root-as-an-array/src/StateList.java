import normalizer.intrinsics.N;

class StateList {
    @N.EntryState
    int baseline;
    @N.EntryState
    int[] values;

    int update(int next) {
        int prior = baseline;
        int[] alias = values;
        values[0] = next;
        return alias[0] - prior;
    }
}

class Beans {
    static final StateList ENTRY = new StateList();
    static {
        ENTRY.values = new int[0];
    }
}
