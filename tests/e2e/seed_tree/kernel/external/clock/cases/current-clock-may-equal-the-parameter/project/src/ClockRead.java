import normalizer.intrinsics.N;

class ClockRead {
    static boolean run(long start) {
        return N.currentTimeMillis() == start;
    }
}
