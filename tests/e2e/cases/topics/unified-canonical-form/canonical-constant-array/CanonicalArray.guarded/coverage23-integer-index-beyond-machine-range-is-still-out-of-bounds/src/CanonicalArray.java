class CanonicalArray {
    static int guarded() {
        int[] values = { 41 };
        try {
            return values[2147483647 + 1];
        } catch (ArrayIndexOutOfBoundsException ignored) {
            return 901;
        }
    }
}
