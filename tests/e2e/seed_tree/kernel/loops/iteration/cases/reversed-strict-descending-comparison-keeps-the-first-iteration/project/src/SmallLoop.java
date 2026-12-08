class SmallLoop {
    static int total() {
        int sum = 0;
        for (int i = 2; 0 < i; i--) sum += i + 1;
        return sum;
    }
}
