class CanonicalArray {
    static int digits(boolean shortSide) {
        int[] small = {2};
        int[] large = {3, 4};
        int[] selected = shortSide ? small : large;
        int index = shortSide ? 0 : 1;
        return selected[index];
    }
}
