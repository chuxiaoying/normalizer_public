class Calculator {
    static int summarize(int value) {
        return new Amount(value).primary();
    }
}
record Amount(int primary) { public int primary() { return shifted(); } int shifted() { return primary + 3; } }
