import normalizer.intrinsics.N;

class StateList {
    @N.EntryState
    int[] values;

    int update(int next) {
        int[] target = {0};
        int[] original = values;
        target = original;
        target[0] = next;
        return original[0];
    }
}

class Beans {
    static final StateList ENTRY = new StateList();
    static {
        ENTRY.values = new int[0];
    }
}
