class Demo {
    static int run(int n) {
        int[] values = {n, 2, 3};
        int sum = 0;
        for (int total : values) {
            total = total + 1;
            sum += total;
        }
        return sum + values[0];
    }
}
