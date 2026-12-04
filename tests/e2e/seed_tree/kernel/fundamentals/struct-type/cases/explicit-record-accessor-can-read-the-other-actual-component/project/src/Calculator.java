class Calculator {
    static int summarize(int value) {
        return new Amount(value, 9).primary();
    }
}
record Amount(int primary, int other) { public int primary() { return this.other; } }
