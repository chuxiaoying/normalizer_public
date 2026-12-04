class Calculator {
    static int summarize(int value) {
        Amount amount = new Amount(value); return amount.primary();
    }
}
record Amount(int primary) { public int primary() { return this.primary + 2; } }
