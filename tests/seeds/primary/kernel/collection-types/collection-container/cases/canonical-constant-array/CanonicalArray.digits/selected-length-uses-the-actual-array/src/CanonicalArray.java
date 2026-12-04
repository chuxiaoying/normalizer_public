class CanonicalArray {
    static int digits(boolean first) {
        int[] left = {7};
        int[] right = {7, 7};
        int[] selected = first ? left : right;
        return selected.length;
    }
}
