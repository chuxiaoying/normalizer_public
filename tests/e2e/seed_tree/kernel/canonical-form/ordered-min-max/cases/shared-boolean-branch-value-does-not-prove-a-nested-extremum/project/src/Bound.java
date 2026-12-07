import normalizer.intrinsics.N;
class Bound {
    static int run(boolean preferred) {
        int available = preferred ? 2 : 5;
        int result;
        /* @normalizer-ir result = count from [0, N.max(available, 2)) */
        return result;
    }
}
