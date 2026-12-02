import normalizer.intrinsics.N;
class ChoiceBase { int value; }
class StatePick {
    static final StatePick INSTANCE = new StatePick();

    @N.EntryState ChoiceBase seed = new ChoiceBase();
    int choose(int[] values, int seed) {
        int fallback = this.seed.value + seed;
        int selected;
        /* @normalizer-ir selected = choose from values else fallback */
        return selected;
    }
}
