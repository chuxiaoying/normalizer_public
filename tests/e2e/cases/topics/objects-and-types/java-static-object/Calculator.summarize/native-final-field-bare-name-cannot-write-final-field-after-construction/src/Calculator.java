class Calculator {
    static int summarize(int value) {
        return new Amount(value).overwrite(value);
    }
}
class Amount { final int amount; Amount(int value) { this.amount = value; } int overwrite(int value) { amount = value; return amount; } }
