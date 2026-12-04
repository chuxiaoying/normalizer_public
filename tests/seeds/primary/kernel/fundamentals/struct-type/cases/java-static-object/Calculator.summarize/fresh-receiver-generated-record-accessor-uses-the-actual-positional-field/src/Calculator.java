class Calculator {
    static int summarize(int value) {
        return new Amount(value, 5).primary();
    }
}
record Amount(int primary, int secondary) {}
