class Calculator {
    static native int unavailable();
    static int summarize(int value) {
        return new Amount(1).plus(unavailable());
    }
}
class Amount { int amount; Amount(int value) { if (value > 0) throw new IllegalArgumentException("ctor"); this.amount = value; } int plus(int other) { return amount + other; } }
