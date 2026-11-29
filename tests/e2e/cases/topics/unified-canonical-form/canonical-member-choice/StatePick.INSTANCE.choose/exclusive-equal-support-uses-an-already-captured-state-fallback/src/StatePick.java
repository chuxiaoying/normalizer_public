import normalizer.intrinsics.N;

class ChoiceBase { int value; }
class StatePick {
    static final StatePick INSTANCE = new StatePick();
    @N.EntryState ChoiceBase seed = new ChoiceBase();

    int choose(int[] values, int backup, boolean useState) {
        int initial = this.seed.value;
        if (useState) {
            int preferred;
            /* @normalizer-ir preferred = choose from values else initial */
            return preferred;
        }
        int alternative;
        /* @normalizer-ir alternative = choose from values else backup */
        return alternative;
    }
}
