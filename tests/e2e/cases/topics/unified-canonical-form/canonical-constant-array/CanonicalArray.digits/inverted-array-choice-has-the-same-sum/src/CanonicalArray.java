class CanonicalArray {
    static int digits(boolean first) {
        int[] left = {2};
        int[] right = {4, 4};
        int[] selected = !first ? right : left;
        int total = 3;
        for (int value : selected) total += value;
        return total;
    }
}
