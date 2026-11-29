class SmallLoop {
    static int total() {
        int sum = 0;
        for (int i = 0; i < 3; i++) {
            int j = 0;
            do {
                sum += i + j;
                j++;
            } while (j < 2);
        }
        return sum;
    }
}
