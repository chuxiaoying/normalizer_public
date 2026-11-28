class Calculator {
    static int summarize(int value) {
        return new Amount(value, 9).other();
    }
}
record Amount(int primary, int other) { public int primary() { return primary + 1; } }
