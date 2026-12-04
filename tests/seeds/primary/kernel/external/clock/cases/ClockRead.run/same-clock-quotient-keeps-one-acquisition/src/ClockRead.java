import normalizer.intrinsics.N;

class ClockRead {
    static boolean run() {
        long interval = N.currentTimeMillis() / 5;
        return interval >= interval;
    }
}
