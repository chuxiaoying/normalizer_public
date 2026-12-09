import normalizer.intrinsics.N;

class Calculator {
    static boolean decide() { throw new IllegalArgumentException(); }
    static int consume(int input) { N.currentTimeMillis(); return input; }
    static int summarize() {
        int value = 7;
        try {
            value = consume(decide() ? 1 : 2);
        } catch (IllegalArgumentException failure) {
            return value;
        }
        return value;
    }
}
