class Calculator {
    static int summarize(int value) {
        return new Amount(value).recompute();
    }
}
record Amount(int primary) {
    native int recompute();
}
