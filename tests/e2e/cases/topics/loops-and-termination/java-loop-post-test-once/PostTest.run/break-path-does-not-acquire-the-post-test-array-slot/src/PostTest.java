class PostTest {
    static int run(boolean stop, int[] values) {
        int count = 0;
        do { if (stop) break; count++; } while (values[0] < 0 && values[0] >= 0);
        return count;
    }
}
