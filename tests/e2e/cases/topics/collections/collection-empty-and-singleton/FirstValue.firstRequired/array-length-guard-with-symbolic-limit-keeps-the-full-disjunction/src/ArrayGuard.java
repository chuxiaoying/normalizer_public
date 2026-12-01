class ArrayGuard {
    static int run(int[] values, int limit, boolean fallback) {
        if (values.length <= limit || fallback) {
            throw new IllegalArgumentException();
        }
        return values.length;
    }
}
