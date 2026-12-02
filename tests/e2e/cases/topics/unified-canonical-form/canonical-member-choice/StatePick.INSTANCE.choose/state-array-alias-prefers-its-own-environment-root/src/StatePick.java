import normalizer.intrinsics.N;
class StatePick {
    @N.EntryState int[] values;
    int select(int backup) {
        int[] borrowed = values;
        int[] members = borrowed;
        int shifted = backup - 2;
        int picked;
        /* @normalizer-ir picked = choose from members else shifted */
        return picked;
    }
}
class Beans {
    static final StatePick ENTRY = new StatePick();
    static { ENTRY.values = new int[0]; }
}
