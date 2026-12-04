class CanonicalArray {
    static int digits(boolean first) {
        int[] left = {2};
        int[] right = {4};
        int[] selected = first ? left : right;
        selected[0] = 9;
        return left[0] * 10 + right[0];
    }
}
