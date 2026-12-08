class Entry {
    static int run() {
        int[] first = new int[] {2, 3};
        int[][] groups = new int[][] {first, new int[] {4}};
        first[1] = 7;
        int result;
        /* @normalizer-ir result = sum from groups as row yield
            sum from row as value let net = value - 1 where net <= 2 yield net */
        return result;
    }
}
