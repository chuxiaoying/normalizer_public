class SmallLoop {
    static int total() {
        int sum = 0;
        for (int i = 0; i < 3; i++, i--) {
            sum += i;
        }
        return sum;
    }
}
