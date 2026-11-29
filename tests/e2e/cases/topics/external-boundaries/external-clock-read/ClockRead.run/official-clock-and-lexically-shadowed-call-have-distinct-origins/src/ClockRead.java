import normalizer.intrinsics.N;
class AppClock {
    long currentTimeMillis() { return 7; }
}
class ClockRead {
    static long run(boolean sample) {
        if (sample) return N.currentTimeMillis();
        AppClock N = new AppClock();
        return N.currentTimeMillis();
    }
}
