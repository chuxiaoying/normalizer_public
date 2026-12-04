class SmallLoop {
    static int total(int n, boolean flag) {
        int sum = 0;
        for (int i = 0; i < n; i++) {
            if (flag) {
                sum = 1;
            }
        }
        return sum;
    }
}
