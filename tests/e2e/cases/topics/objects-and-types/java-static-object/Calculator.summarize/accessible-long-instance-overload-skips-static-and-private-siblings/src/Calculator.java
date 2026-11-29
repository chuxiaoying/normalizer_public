class Calculator {
    static long summarize(long value) {
        return new Counter().adjust(value);
    }
}
class Counter {
    static long adjust(boolean flag) { return -5L; }
    private long adjust(int steps) { return -7L; }
    long adjust(long steps) { return steps + 4L; }
}
