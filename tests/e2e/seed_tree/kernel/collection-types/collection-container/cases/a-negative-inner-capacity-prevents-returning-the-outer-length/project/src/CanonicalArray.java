class CanonicalArray {
    static int sized(boolean rejectCapacity) {
        if (rejectCapacity) {
            return (new int[][] { new int[] { 8 }, new int[-1] }).length;
        }
        return (new int[][] { new int[0], new int[] { 8 }, new int[3] }).length;
    }
}
