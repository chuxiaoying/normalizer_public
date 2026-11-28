class CanonicalArray {
    static int digits(boolean first) {
        int[] left = {2};
        int[] right = {};
        int[] selected = first ? left : right;
        try { selected[0] = 9; }
        catch (ArrayIndexOutOfBoundsException exhausted) { return 8; }
        return left[0];
    }
}
