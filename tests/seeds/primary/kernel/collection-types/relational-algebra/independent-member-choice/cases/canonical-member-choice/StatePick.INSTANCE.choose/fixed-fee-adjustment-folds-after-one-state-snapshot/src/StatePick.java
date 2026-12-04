import normalizer.intrinsics.N;

class StatePick {
    static final StatePick INSTANCE = new StatePick();
    @N.EntryState boolean discounted;

    int choose() {
        boolean rateAtEntry = discounted;
        int baseFee = rateAtEntry ? 100 : 200;
        return baseFee + 15;
    }
}
