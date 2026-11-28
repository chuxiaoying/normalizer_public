class Calculator {
    static int summarize(int value) {
        return new Amount(value).primary(2);
    }
}
record Amount(int primary) { public int primary() { return primary + 1; } int primary(int delta) { return primary + delta; } }
