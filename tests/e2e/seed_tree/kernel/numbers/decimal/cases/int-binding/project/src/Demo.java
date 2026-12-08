import normalizer.intrinsics.N;
class Demo {
    static int run(int x) {
        int total = 0;
        /* @normalizer-ir total = N.round(1.5 * 2, 0, N.HALF_UP) */
        return total;
    }
}
