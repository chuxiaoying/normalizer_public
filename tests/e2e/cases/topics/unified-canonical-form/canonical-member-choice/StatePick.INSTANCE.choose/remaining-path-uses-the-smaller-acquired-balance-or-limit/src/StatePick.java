import normalizer.intrinsics.N;

class StatePick {
    static final StatePick INSTANCE = new StatePick();
    @N.EntryState int balance;

    int choose(int limit, boolean disabled) {
        int available = balance;
        if (disabled) return 7;
        return available < limit ? available : limit;
    }
}
