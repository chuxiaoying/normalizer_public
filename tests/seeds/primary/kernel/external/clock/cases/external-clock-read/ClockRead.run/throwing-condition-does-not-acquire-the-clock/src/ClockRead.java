import normalizer.intrinsics.N;

class ClockRead {
    static boolean unavailableDecision() {
        throw new IllegalArgumentException();
    }

    static long run() {
        return unavailableDecision() ? N.currentTimeMillis() : 0L;
    }
}
