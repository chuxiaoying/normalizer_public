class CanonicalArray {
    static int guarded() {
        int[] values = { 41 };
        try {
            return values[2147483647 + 2147483647 + 2];
        } catch (ArrayIndexOutOfBoundsException ignored) {
            return 901;
        }
    }
}
