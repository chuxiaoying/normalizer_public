class SmallLoop {
    static int total(int value) {
        int[] limits = {1};
        while (limits[1] > 0) { value = value + 7; }
        return value;
    }
}
