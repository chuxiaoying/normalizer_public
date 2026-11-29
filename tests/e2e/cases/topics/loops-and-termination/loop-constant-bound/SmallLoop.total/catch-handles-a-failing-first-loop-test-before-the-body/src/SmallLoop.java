class SmallLoop {
    static int total() {
        int[] values = new int[0];
        try {
            while (values[0] < 0) { return 7; }
            return 2;
        } catch (ArrayIndexOutOfBoundsException ignored) {
            return 17;
        }
    }
}
