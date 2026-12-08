class Entry {
    static int run(int threshold) {
        int[][] groups = new int[][] { new int[] {2}, new int[] {4} };
        int result;
        /* @normalizer-ir result = sum from groups as row yield
            sum from row as value where value <= threshold yield value */
        return result;
    }
}
