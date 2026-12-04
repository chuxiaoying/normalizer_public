class CanonicalArray {
    static int sized(boolean firstArray, boolean firstSlot) {
        int[] left = {0, 0};
        int[] right = {0, 0};
        int[] selected = firstArray ? left : right;
        selected[firstSlot ? 0 : 1] = 9;
        return left[0] + right[1];
    }
}
