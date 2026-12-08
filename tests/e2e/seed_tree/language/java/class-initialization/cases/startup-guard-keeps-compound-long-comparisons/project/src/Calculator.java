record Amount(int value) {
    static {
        if (2147483648L > 0L && 1L != 0L) throw new IllegalStateException();
    }
}
class Calculator {
    static int run(int value) {
        return new Amount(value).value();
    }
}
