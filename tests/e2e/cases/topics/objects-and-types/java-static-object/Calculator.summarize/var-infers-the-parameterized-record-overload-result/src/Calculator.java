class Calculator {
    static int summarize(int value) {
        var adjusted = new Amount(value).primary(2);
        return adjusted;
    }
}
record Amount(int primary) { public int primary() { return primary + 1; } int primary(int delta) { return primary + delta; } }
