import normalizer.intrinsics.N;

class ClockRead {
    static long run() {
        return difference(N.currentTimeMillis(), N.currentTimeMillis());
    }

    static long difference(long first, long second) {
        return second - first;
    }
}
