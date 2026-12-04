class CanonicalArray {
    static int sized(boolean includeOverflowPage) {
        if (includeOverflowPage) {
            return (new int[][] { new int[] { 7 }, null }).length;
        }
        return (new int[][] { new int[] { 7 } }).length;
    }
}
