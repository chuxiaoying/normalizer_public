import normalizer.intrinsics.N;
final class Entry {
    static double run() {
        double result;
        /* @normalizer-ir result = N round(1.25, 1, N.HALF_EVEN) */
        return result;
    }
}
