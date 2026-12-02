class SmallLoop {
    static int total(int count) {
        int result = 0;
        for (var units : count) result += units;
        return result;
    }
}
