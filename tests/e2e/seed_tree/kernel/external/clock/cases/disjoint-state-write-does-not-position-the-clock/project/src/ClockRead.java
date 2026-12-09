import normalizer.intrinsics.N;

class ClockRead {
    @N.EntryState int count;

    long run(boolean enabled, int next) {
        if (enabled) return N.currentTimeMillis();
        count = next;
        return 0L;
    }
}

class Beans {
    static final ClockRead ENTRY = new ClockRead();
}
