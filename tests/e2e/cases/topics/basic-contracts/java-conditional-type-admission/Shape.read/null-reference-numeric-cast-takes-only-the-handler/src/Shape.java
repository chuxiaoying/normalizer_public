class Shape {
    static long read(boolean choose, int[] values, int value) {
        Object stored = null;
        try {
            return (long) stored;
        } catch (NullPointerException missing) {
            return choose ? value : 1;
        }
    }
}
