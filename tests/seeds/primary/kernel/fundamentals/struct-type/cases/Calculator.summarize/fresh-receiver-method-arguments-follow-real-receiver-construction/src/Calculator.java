class Calculator {
    static int summarize(int value) {
        return new Amount(value).plus(2);
    }
}
class Amount { final int amount; Amount(int value) { this.amount = value; } int plus(int other) { return amount + other; } }
