class CanonicalArray {
    static int sized(boolean keepCachedPage) {
        int[] cachedPage = { 7, 11 };
        int[] alias = cachedPage;
        if (keepCachedPage) {
            return (new int[][] { alias, new int[] { 13 } }).length;
        }
        return (new int[][] { new int[] { 13 } }).length;
    }
}
