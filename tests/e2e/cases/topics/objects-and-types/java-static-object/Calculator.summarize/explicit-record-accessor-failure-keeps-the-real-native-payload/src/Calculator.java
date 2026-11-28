class Calculator {
    static int summarize(int value) {
        return new Amount(value).primary();
    }
}
record Amount(int primary) { public int primary() { throw new IllegalArgumentException("invalid"); } }
