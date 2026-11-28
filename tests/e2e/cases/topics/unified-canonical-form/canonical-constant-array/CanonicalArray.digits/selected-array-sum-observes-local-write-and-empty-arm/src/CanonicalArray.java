class CanonicalArray {
    static int digits(boolean first) {
        int[] left = new int[2];
        left[0] = 7;
        int[] right = {};
        int[] selected = first ? left : right;
        int total = 3;
        for (int value : selected) total += value + 2;
        return total;
    }
}
