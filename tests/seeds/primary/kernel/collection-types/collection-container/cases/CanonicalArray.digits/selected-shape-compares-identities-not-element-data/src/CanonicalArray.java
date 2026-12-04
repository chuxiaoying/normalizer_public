class CanonicalArray {
    static boolean digits(boolean shortSide) {
        int[] small = {2};
        int[] large = {3, 4};
        int[] selected = shortSide ? small : large;
        return selected == small;
    }
}
