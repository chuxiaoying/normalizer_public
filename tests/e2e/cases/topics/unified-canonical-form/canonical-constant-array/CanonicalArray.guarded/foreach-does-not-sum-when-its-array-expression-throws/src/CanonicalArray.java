class CanonicalArray {
    static int unavailableLength() { throw new IllegalArgumentException(); }

    static int guarded(boolean unavailable, int initial) {
        int total = initial;
        if (unavailable) {
            for (int value : new int[unavailableLength()]) {
                total = total + (value + 1);
            }
        } else {
            for (int value : new int[2]) {
                total = total + (value + 1);
            }
        }
        return total;
    }
}
