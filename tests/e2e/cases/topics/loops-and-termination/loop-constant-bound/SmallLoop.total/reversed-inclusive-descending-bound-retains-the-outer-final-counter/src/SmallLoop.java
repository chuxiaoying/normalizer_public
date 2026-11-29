class SmallLoop {
    static int total() {
        int i = 99; int sum = 0;
        for (i = 2; 0 <= i; i--) sum += i;
        return sum * 10 + i;
    }
}
