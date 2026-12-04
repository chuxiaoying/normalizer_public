record Amount(int primary) {
    static {
        int minimum = 0;
        int maximum = 100;
        if (minimum > maximum) {
            throw new IllegalStateException("invalid configured limits");
        }
    }
}
class Calculator {
    static int summarize(int value) {
        return new Amount(value).primary();
    }
}
