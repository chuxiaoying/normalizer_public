import normalizer.intrinsics.N;
class StatePick {
    @N.EntryState int[] values;
    int select(int backup) {
        int[] members = values;
        int picked;
        /* @normalizer-ir picked = choose from members else backup */
        return picked;
    }
}
class Beans {
    static final StatePick ENTRY = new StatePick();
    static { ENTRY.values = new int[0]; }
}
