class SmallLoop {
    static int total() {
        int i = 0;
        int sum = 0;
        for (i = 5; i >= 0; i--) {
            {
                if (4 == i) {
                    i = 2;
                } else {
                    sum += i + 1;
                }
                sum += i;
            }
        }
        return sum;
    }
}
