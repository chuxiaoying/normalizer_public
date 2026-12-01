import normalizer.intrinsics.N;
class Beans { static final StateList ENTRY = new StateList(); }
class StateList {
    @N.EntryState int[] values;
    boolean update(int[] input) {
        StateList alias = this;
        alias.values = input;
        return alias.values == input;
    }
}
