import normalizer.intrinsics.N;

class StateList {
    @N.EntryState
    int[] values;

    int update(int[] input) {
        int[] local = {0};
        local[0] = input.length;
        return values.length == 0 ? local[0] : values.length;
    }
}

class Beans {
    static final StateList ENTRY = new StateList();
    static {
        ENTRY.values = new int[0];
    }
}
