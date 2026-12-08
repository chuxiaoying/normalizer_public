class SmallLoop {
    static long total() {
        long sum = 0L;
        for (long i = -1L; i < 2L; ++i) sum += i + 2;
        return sum;
    }
}
