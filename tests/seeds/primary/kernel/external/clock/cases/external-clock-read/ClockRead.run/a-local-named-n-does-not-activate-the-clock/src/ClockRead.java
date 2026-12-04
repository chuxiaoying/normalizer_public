import normalizer.intrinsics.N;
class AppClock {
    long currentTimeMillis() { return 7; }
}
class ClockRead {
    static long run() {
        AppClock N = new AppClock();
        return N.currentTimeMillis();
    }
}
