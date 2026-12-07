import normalizer.intrinsics.N;

class Bound {
    static int run() {
        int result;
        /* @normalizer-ir result = sum from [0, 5) as i where i < N.max(2, 3) yield i * 2 */
        return result;
    }
}
