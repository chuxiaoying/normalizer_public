class Demo {
    static int run(int x) {
        int total = 0;
        /* @normalizer-ir total = round(1.5 * 2, 0, HALF_UP) */
        return total;
    }
}
