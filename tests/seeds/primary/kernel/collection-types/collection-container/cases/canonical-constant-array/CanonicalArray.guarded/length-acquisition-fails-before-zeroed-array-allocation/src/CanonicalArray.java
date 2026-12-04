class CanonicalArray {
    static int unavailableLength() { throw new IllegalArgumentException(); }

    static int guarded(boolean useUnavailableLength) {
        try {
            if (useUnavailableLength) {
                int[] values = new int[unavailableLength()];
                return values.length;
            }
            int[] fallback = new int[2];
            return fallback.length;
        } catch (IllegalArgumentException missingLength) {
            return -1;
        }
    }
}
