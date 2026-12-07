import normalizer.intrinsics.N;

class Bound {
    static int run() {
        int result;
        /* @normalizer-ir result = first from [0, 5) as i where i >= N.min(2, 3) yield i else -1 */
        return result;
    }
}
