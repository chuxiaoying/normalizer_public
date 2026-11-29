class Calculator {
    static long summarize(long value) {
        return new Offset(6L).apply(value);
    }
}
class Offset {
    private final long increment;
    Offset(long increment) {
        this.increment = increment;
    }

    <T> long apply(int ignored) {
        return -7L;
    }

    long apply(long value) {
        return value + increment;
    }
}
