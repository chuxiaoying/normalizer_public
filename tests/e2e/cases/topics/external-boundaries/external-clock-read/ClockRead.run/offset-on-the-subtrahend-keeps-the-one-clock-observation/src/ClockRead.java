import normalizer.intrinsics.N;

class ClockRead {
    static long run() {
        long observed = N.currentTimeMillis();
        long deadline = observed + 7;
        return observed - deadline;
    }
}
