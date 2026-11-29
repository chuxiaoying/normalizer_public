class CanonicalArray {
    static int digits(boolean compact, int next) {
        int[] lanes = {4, 6, 9};
        int chosen = compact ? 1 : 2;
        if (!compact) return lanes[2];
        lanes[chosen] = next;
        return lanes[1];
    }
}
