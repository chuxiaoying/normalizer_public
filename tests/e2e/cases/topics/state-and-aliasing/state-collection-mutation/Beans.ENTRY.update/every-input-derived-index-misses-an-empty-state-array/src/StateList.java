import normalizer.intrinsics.N;

class StateList {
    @N.EntryState
    int[] values;

    int update(int[] input) {
        if (values.length == 0) values[input.length] = input.length;
        return input.length;
    }
}

class Beans {
    static final StateList ENTRY = new StateList();
    static {
        ENTRY.values = new int[0];
    }
}
