class CanonicalArray {
    static int digits(boolean skip) {
        int[] counts = {7};
        long[] totals = {12L};
        return (skip ? counts : totals)[0];
    }
}
