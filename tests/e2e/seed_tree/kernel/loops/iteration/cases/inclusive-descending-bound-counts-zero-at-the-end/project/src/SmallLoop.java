class SmallLoop {
    static int total() {
        int sum = 0;
        for (int i = 2; i >= 0; i--) sum += i + 1;
        return sum;
    }
}
