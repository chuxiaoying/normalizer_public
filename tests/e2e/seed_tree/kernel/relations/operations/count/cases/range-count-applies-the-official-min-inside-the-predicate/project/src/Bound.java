import normalizer.intrinsics.N;

class Bound {
    static int run() {
        int result;
        /* @normalizer-ir result = count from [0, 5) as i where i < N.min(3, 8) */
        return result;
    }
}
