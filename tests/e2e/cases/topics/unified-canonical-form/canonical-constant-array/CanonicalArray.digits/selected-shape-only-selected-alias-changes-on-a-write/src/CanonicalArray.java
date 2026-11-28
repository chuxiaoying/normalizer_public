class CanonicalArray {
    static int digits(boolean shortSide) {
        int[] small = {2};
        int[] large = {3, 4};
        int[] selected = shortSide ? small : large;
        selected[0] = 6;
        return small[0] * 10 + large[0];
    }
}
