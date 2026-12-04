class CanonicalArray {
    static int digits(Object raw) {
        int[] values = new int[]{raw, 7};
        return values[0] * 10 + values[1];
    }
}
