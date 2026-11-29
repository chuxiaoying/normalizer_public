class SmallLoop {
    static int total() {
        int gate = 1;
        int i = 0;
        int sum = 0;
        for (i = 0; i < 5; i++) {
            if (1 == gate) {
                sum += i + 1;
            }
            if (i == 1) {
                i = 3;
            }
        }
        return sum;
    }
}
