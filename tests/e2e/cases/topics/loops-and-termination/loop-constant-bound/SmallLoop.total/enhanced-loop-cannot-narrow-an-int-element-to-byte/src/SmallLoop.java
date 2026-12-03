class SmallLoop {
    static int total(boolean priority) {
        int[] loads = priority ? new int[] {4, 7, 3} : new int[] {2, 5};
        int result = 0;
        for (byte units : loads) result += units;
        return result;
    }
}
