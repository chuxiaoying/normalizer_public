class SmallLoop {
    static int total(int n) {
        int sum = 0;
        for (int i = 4000000000L; i < n; i++) {
            sum = 1;
        }
        return sum;
    }
}
