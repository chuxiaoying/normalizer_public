class SmallLoop {
    static int total(int count) {
        int result = 0;
        for (int units : count) result += units;
        return result;
    }
}
